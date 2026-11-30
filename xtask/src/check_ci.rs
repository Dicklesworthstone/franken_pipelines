#![forbid(unsafe_code)]

//! BD-008 CI determinism lane matrix (L1-L4), ADR governance, roster-first gate,
//! and BDF-010 lane/aggregate receipt validator (`xtask check-ci`).
//!
//! Pre-product CI diagnostic check only: never emits product refusal codes.
//! Reuses shared `crate::{hash, json, toml_lite, check_roster, check_scaffold}`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::check_roster::{evaluate_roster, parse_roster_str, RunnerVerdict};
use crate::check_scaffold::EXPECTED_TOOLCHAIN;
use crate::hash::{blake3, is_valid_blake3_digest, is_valid_sha256_digest};
use crate::json::{self, escape_str as jstr, opt_str, str_array, Json};
use crate::toml_lite::{self, Value};

pub(crate) const EXPECTED_CARGO_DENY_VERSION: &str = "0.20.2";
const LINUX_CD_SHA: &str = "9f12ed4c49936e09b48bf862b595cde2fe64fcbd9d74dfacac6131ca824c8d5f";
const DARWIN_CD_SHA: &str = "fe67d82a10d8597a3549364cb733a3f9cc1bfff9031b7ae46384a9f2a72090c3";

pub(crate) const EXPECTED_LANES: &[(&str, &str, &str, &str)] = &[
    ("L1", "x86_64-unknown-linux-gnu", "debug", LINUX_CD_SHA),
    ("L2", "x86_64-unknown-linux-gnu", "release", LINUX_CD_SHA),
    ("L3", "aarch64-apple-darwin", "debug", DARWIN_CD_SHA),
    ("L4", "aarch64-apple-darwin", "release", DARWIN_CD_SHA),
];
const EXPECTED_PROFILES: &[&str] = &["m0", "m0-kill-fsql"];
const COVERED_CRATES: &[&str] = &["asupersync", "fsqlite", "frankensim"];
const ALL_ADRS: &[&str] = &[
    "ADR-NAME-01", "ADR-RNG-01", "ADR-LEAD-01", "ADR-LEAD-02", "ADR-LEAD-03",
    "ADR-LEAD-04", "ADR-LEAD-05", "ADR-LEAD-06", "ADR-LEAD-07", "ADR-LEAD-08",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LaneSpec {
    pub(crate) id: String,
    pub(crate) target: String,
    pub(crate) mode: String,
    pub(crate) cargo_deny_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LanesConfig {
    pub(crate) required_checks: Vec<String>,
    pub(crate) lanes: BTreeMap<String, LaneSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RunnerGateResult {
    pub(crate) admitted: bool,
    pub(crate) mode: String,
    pub(crate) roster_digest: String,
    pub(crate) covered_crates_found: Vec<String>,
    pub(crate) diagnostic: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LaneReceipt {
    pub(crate) evidence_class: String,
    pub(crate) lane_id: String,
    pub(crate) target: String,
    pub(crate) mode: String,
    pub(crate) toolchain: String,
    pub(crate) candidate_rev: String,
    pub(crate) plan_rev: String,
    pub(crate) stack_lock_digest: String,
    pub(crate) declared_profiles: Vec<String>,
    pub(crate) resolved_profiles: Vec<String>,
    pub(crate) runner_operator: String,
    pub(crate) runner_model_family: String,
    pub(crate) covered_build: bool,
    pub(crate) roster_admitted: bool,
    pub(crate) roster_digest: String,
    pub(crate) checks: BTreeMap<String, String>,
    pub(crate) exact_digest: String,
    pub(crate) bitwise_portable_digest: String,
    pub(crate) verdict: String,
    pub(crate) diagnostic: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AggregateReceipt {
    pub(crate) evidence_class: String,
    pub(crate) candidate_rev: String,
    pub(crate) plan_rev: String,
    pub(crate) stack_lock_digest: String,
    pub(crate) toolchain: String,
    pub(crate) declared_profiles: Vec<String>,
    pub(crate) resolved_profiles: Vec<String>,
    pub(crate) lanes_present: Vec<String>,
    pub(crate) lanes_missing: Vec<String>,
    pub(crate) exact_digest: Option<String>,
    pub(crate) bitwise_portable_digest: Option<String>,
    pub(crate) qualified: bool,
    pub(crate) verdict: String,
    pub(crate) diagnostics: Vec<String>,
}

fn toml_str<'a>(tbl: &'a BTreeMap<String, Value>, k: &str) -> &'a str {
    tbl.get(k).and_then(Value::as_str).unwrap_or("")
}

fn toml_str_vec(tbl: &BTreeMap<String, Value>, k: &str) -> Vec<String> {
    tbl.get(k)
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
        .unwrap_or_default()
}

pub(crate) fn validate_lanes_toml(raw: &str, label: &str) -> Result<LanesConfig, Vec<String>> {
    let doc = toml_lite::parse(raw).map_err(|e| vec![format!("ci_lanes_parse ({label}): {e}")])?;
    let mut errs = Vec::new();
    if doc.root.get("schema").and_then(Value::as_i64) != Some(1) {
        errs.push(format!("ci_lanes_schema ({label}): expected schema = 1"));
    }
    for (code, key, exp) in [
        ("ci_lanes_toolchain", "toolchain", EXPECTED_TOOLCHAIN),
        ("ci_lanes_cargo_deny_pin", "cargo_deny_version", EXPECTED_CARGO_DENY_VERSION),
        ("ci_lanes_cargo_deny_env", "require_cargo_deny_env", "BD004_REQUIRE_CARGO_DENY"),
    ] {
        let got = toml_str(&doc.root, key);
        if got != exp {
            errs.push(format!("{code} ({label}): expected `{exp}`, got `{got}`"));
        }
    }
    if doc.root.get("covered_build_allowed").and_then(Value::as_bool) != Some(false) {
        errs.push(format!("ci_lanes_covered_forbidden ({label}): M0 lanes require covered_build_allowed = false"));
    }
    let declared_profiles = toml_str_vec(&doc.root, "declared_profiles");
    for p in EXPECTED_PROFILES {
        if !declared_profiles.iter().any(|x| x == p) {
            errs.push(format!("ci_lanes_profile_missing ({label}): missing `{p}`"));
        }
    }
    let required_checks = toml_str_vec(&doc.root, "required_checks");
    for req in [
        "check-roster", "check-scaffold", "check-contract", "check-budgets",
        "check-layers", "check-scope", "check-deps", "check-stack-lock",
        "check-cx", "check-names", "check-lifts", "check-flags", "check-claims", "check-ci",
    ] {
        if !required_checks.iter().any(|c| c == req) {
            errs.push(format!("ci_lanes_missing_check ({label}): required_checks missing `{req}`"));
        }
    }
    let mut lanes = BTreeMap::new();
    match doc.root.get("lane").and_then(Value::as_array) {
        None => errs.push(format!("ci_lanes_missing_array ({label}): expected [[lane]] entries")),
        Some(arr) => for (idx, item) in arr.iter().enumerate() {
            let Some(t) = item.as_table() else {
                errs.push(format!("ci_lanes_row_type ({label}): lane[{idx}] is not a table"));
                continue;
            };
            let (id, target, mode, sha) = (toml_str(t, "id"), toml_str(t, "target"), toml_str(t, "mode"), toml_str(t, "cargo_deny_sha256"));
            let det = toml_str_vec(t, "determinism_classes");
            if id.is_empty() || target.is_empty() || mode.is_empty() {
                errs.push(format!("ci_lanes_row_fields ({label}): lane[{idx}] missing id/target/mode"));
                continue;
            }
            if !is_valid_sha256_digest(&format!("sha256:{sha}")) {
                errs.push(format!("ci_lanes_sha256 ({label}): lane `{id}` invalid cargo_deny_sha256"));
            }
            for cls in ["Exact", "BitwisePortable"] {
                if !det.iter().any(|c| c == cls) {
                    errs.push(format!("ci_lanes_det_class ({label}): lane `{id}` missing `{cls}`"));
                }
            }
            let spec = LaneSpec { id: id.into(), target: target.into(), mode: mode.into(), cargo_deny_sha256: sha.into() };
            if lanes.insert(id.to_owned(), spec).is_some() {
                errs.push(format!("ci_lanes_duplicate ({label}): duplicate lane `{id}`"));
            }
        },
    }
    if lanes.len() != EXPECTED_LANES.len() {
        errs.push(format!("ci_lanes_count ({label}): expected {} tuples (L1-L4), found {}", EXPECTED_LANES.len(), lanes.len()));
    }
    for (id, exp_t, exp_m, exp_sha) in EXPECTED_LANES {
        match lanes.get(*id) {
            None => errs.push(format!("ci_lanes_missing_tuple ({label}): missing `{id}` ({exp_t}/{exp_m})")),
            Some(s) => {
                if s.target != *exp_t || s.mode != *exp_m {
                    errs.push(format!("ci_lanes_tuple_mismatch ({label}): `{id}` is {}/{}, expected {exp_t}/{exp_m}", s.target, s.mode));
                }
                if s.cargo_deny_sha256 != *exp_sha {
                    errs.push(format!("ci_lanes_sha256_mismatch ({label}): `{id}` cargo_deny_sha256 drifted"));
                }
            }
        }
    }
    if errs.is_empty() { Ok(LanesConfig { required_checks, lanes }) } else { Err(errs) }
}

pub(crate) fn validate_workflow_yaml(raw: &str, lanes: &LanesConfig, label: &str) -> Vec<String> {
    let mut errs = Vec::new();
    for (code, tok) in [
        ("ci_wf_permissions", "contents: read"),
        ("ci_wf_toolchain", EXPECTED_TOOLCHAIN),
        ("ci_wf_fail_fast_false", "fail-fast: false"),
        ("ci_wf_cargo_deny_require", "BD004_REQUIRE_CARGO_DENY: \"1\""),
        ("ci_wf_cargo_deny_ver", "CARGO_DENY_VERSION: \"0.20.2\""),
        ("ci_wf_covered_false", "COVERED_BUILD: \"false\""),
        ("ci_wf_emit_receipt", "--emit-receipt"),
        ("ci_wf_aggregate_job", "needs: [lane]"),
        ("ci_wf_aggregate_cmd", "--aggregate-receipts"),
    ] {
        if !raw.contains(tok) {
            errs.push(format!("{code} ({label}): missing `{tok}`"));
        }
    }
    for (id, target, mode, sha) in EXPECTED_LANES {
        if !raw.contains(&format!("lane_id: {id}")) || !raw.contains(&format!("target: {target}"))
            || !raw.contains(&format!("mode: {mode}")) || !raw.contains(sha)
        {
            errs.push(format!("ci_wf_missing_lane ({label}): missing lane `{id}` ({target}/{mode}) or sha256"));
        }
    }
    for chk in &lanes.required_checks {
        if !raw.contains(chk.as_str()) {
            errs.push(format!("ci_wf_missing_check ({label}): workflow does not invoke `{chk}`"));
        }
    }
    match (raw.find("check-roster"), raw.find("--check-runner"), raw.find("check-scaffold"), raw.find("cargo test")) {
        (Some(r), Some(rn), Some(s), Some(t)) if r < s && rn < s && s < t => {}
        _ => errs.push(format!("ci_wf_roster_order ({label}): roster gate must precede check-scaffold and cargo test")),
    }
    for (idx, line) in raw.lines().enumerate() {
        let t = line.trim();
        if !t.starts_with('#') && (t.contains("cargo build") || t.contains("cargo test"))
            && COVERED_CRATES.iter().any(|c| t.contains(c))
        {
            errs.push(format!("ci_wf_covered_build ({label}:{}): covered crate build forbidden in M0", idx + 1));
        }
    }
    errs
}

fn norm_text(s: &str) -> String {
    s.chars().filter(|c| !matches!(c, '*' | '`')).collect::<String>().to_ascii_lowercase()
}

pub(crate) fn validate_single_adr(adr_id: &str, text: &str) -> Vec<String> {
    let mut errs = Vec::new();
    let norm = norm_text(text);
    let sentences: Vec<&str> = norm.split(['.', '\n']).collect();

    if adr_id.starts_with("ADR-LEAD-0") && adr_id != "ADR-LEAD-08"
        && (!text.contains("planning/draft/ASSEMBLY_NOTES.md") || !text.contains("Lead decisions on REGISTRIES.md open points"))
    {
        errs.push(format!("adr_provenance_missing ({adr_id}): must cite planning/draft/ASSEMBLY_NOTES.md lead decisions"));
    }

    let required_tokens: Option<&[&str]> = match adr_id {
        "ADR-NAME-01" => Some(&["d-32", "42.1", "fpline-", "fpline-books", "fpline-ledger", "fpline-harvest::calib", "21"]),
        "ADR-RNG-01" => Some(&["philox4x32-10", "blake3", "context string", "call order", "truncation", "am-44", "64-bit", "csprng", "35.5", "rand"]),
        "ADR-LEAD-01" => Some(&["ten", "tariff_effectiveness_claim", "return_to_service"]),
        "ADR-LEAD-02" => Some(&["327-328", "361-364", "fpline-harvest::calib", "no fpline-survey crate"]),
        "ADR-LEAD-03" => Some(&["fpline-books", "fpline-ledger", "books", "log", "retired"]),
        "ADR-LEAD-06" => Some(&["fpline packet prepare --kind", "prepare", "no aliases", "ratebase packet prepare", "manifold packet prepare"]),
        "ADR-LEAD-07" => Some(&["fifth verb class", "read", "compute", "prepare", "record", "admin", "idempotency key", "no release token", "authenticated principal", "prepared effects"]),
        "ADR-LEAD-08" => Some(&["fmt-anchor-1", "lane-scoped", "(seq, digest)", "cell-quar", "cell-aud", "opaque per-lane commitment", "inv-sub-32", "bd-026", "1 readers"]),
        "ADR-LEAD-04" | "ADR-LEAD-05" => Some(&[]),
        _ => None,
    };
    let Some(toks) = required_tokens else {
        return vec![format!("adr_unknown_id: unsupported ADR id `{adr_id}`")];
    };
    for tok in toks {
        if !norm.contains(tok) {
            errs.push(format!("adr_clause_missing ({adr_id}): missing `{tok}`"));
        }
    }

    match adr_id {
        "ADR-RNG-01" => {
            if !sentences.iter().any(|s| s.contains("truncation") && (s.contains("share no") || s.contains("no philox key"))) {
                errs.push(format!("adr_rng_01_truncation ({adr_id}): truncation clause must forbid sharing a Philox key with exposed/invertible streams"));
            }
        }
        "ADR-LEAD-01" => {
            for s in &sentences {
                if s.contains("return_to_service_authorized") {
                    let removed = ["remove", "removed", "forbidden", "retired", "banned"].iter().any(|w| s.contains(w));
                    if !removed || s.contains("canonical spelling") {
                        errs.push(format!("adr_lead_01_forbidden_rts_authorized ({adr_id}): return_to_service_authorized must be removed, never canonical"));
                    }
                }
            }
        }
        "ADR-LEAD-04" => {
            if !sentences.iter().any(|s| s.contains("6xx") && s.contains("exit") && s.contains('7')) {
                errs.push(format!("adr_lead_04_missing_exit7 ({adr_id}): must assign 6xx refusals to exit code 7"));
            }
            for s in &sentences {
                if s.contains("exit") && (s.contains("code 3") || s.contains("exit 3") || s.contains("exits 3"))
                    && !["not", "never", "no aliasing"].iter().any(|w| s.contains(w))
                {
                    errs.push(format!("adr_lead_04_wrong_exit_code ({adr_id}): 6xx refusals must exit 7, never 3"));
                }
            }
        }
        "ADR-LEAD-05" => {
            let prefix = ["FPLINE", "REF", ""].join("-");
            if !text.contains(&format!("{prefix}305")) || !norm.contains("worldmismatch") || !norm.contains("mode not permitted") {
                errs.push(format!("adr_lead_05_missing_305 ({adr_id}): must mandate WorldMismatch code 305 (mode not permitted)"));
            }
            let mut rest = text;
            while let Some(pos) = rest.find(&prefix) {
                let after = &rest[pos + prefix.len()..];
                let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
                if !digits.is_empty() && digits != "305" {
                    errs.push(format!("adr_lead_05_dedicated_code_forbidden ({adr_id}): dedicated gym-only refusal code forbidden"));
                }
                rest = after;
            }
            if !sentences.iter().any(|s| s.contains("dedicated") && (s.contains("no ") || s.contains("not ")))
                || sentences.iter().any(|s| s.contains("dedicated") && s.contains("allocat") && !s.contains("no ") && !s.contains("not "))
            {
                errs.push(format!("adr_lead_05_dedicated_code_forbidden ({adr_id}): must prohibit dedicated gym-only code"));
            }
        }
        "ADR-LEAD-08" => {
            if !text.contains("planning/review/R9_LEAD_DECISIONS.md") || !text.contains("L9-03") {
                errs.push(format!("adr_provenance_missing ({adr_id}): must cite planning/review/R9_LEAD_DECISIONS.md L9-03"));
            }
        }
        _ => {}
    }
    errs
}

fn verify_pinned_manifest(dir: &Path) -> Result<usize, Vec<String>> {
    let mf_path = dir.join("manifest.json");
    let raw = fs::read_to_string(&mf_path).map_err(|e| vec![format!("ci_manifest_read ({}): {e}", mf_path.display())])?;
    let doc = json::parse(&raw).map_err(|e| vec![format!("ci_manifest_json ({}): {e}", mf_path.display())])?;
    let files = doc.get("files").and_then(Json::as_array)
        .ok_or_else(|| vec![format!("ci_manifest_files ({}): missing files array", mf_path.display())])?;
    let mut errs = Vec::new();
    for item in files {
        let rel = item.get("path").and_then(Json::as_str).unwrap_or("");
        let exp = item.get("blake3").and_then(Json::as_str).unwrap_or("");
        if rel.is_empty() || !is_valid_blake3_digest(exp) {
            errs.push(format!("ci_manifest_entry ({}): invalid path or digest", mf_path.display()));
            continue;
        }
        match fs::read(dir.join(rel)) {
            Ok(b) if blake3::prefixed_digest(&b) == exp => {}
            Ok(b) => errs.push(format!("ci_manifest_digest_mismatch ({rel}): expected {exp}, got {}", blake3::prefixed_digest(&b))),
            Err(e) => errs.push(format!("ci_manifest_file_read ({rel}): {e}")),
        }
    }
    if errs.is_empty() { Ok(files.len()) } else { Err(errs) }
}

pub(crate) fn validate_adr_dir(adr_dir: &Path, golden_dir: &Path, repo_root: Option<&Path>) -> Vec<String> {
    let mut errs = Vec::new();
    if !adr_dir.join("README.md").is_file() {
        errs.push(format!("adr_readme_missing ({}): README.md absent", adr_dir.display()));
    }
    for adr_id in ALL_ADRS {
        let p = adr_dir.join(format!("{adr_id}.md"));
        match fs::read_to_string(&p) {
            Ok(txt) => errs.extend(validate_single_adr(adr_id, &txt)),
            Err(e) => errs.push(format!("adr_file_missing ({}): {e}", p.display())),
        }
    }
    if let Err(e) = verify_pinned_manifest(golden_dir) { errs.extend(e); }
    let rulings_path = golden_dir.join("lead-rulings.md");
    match fs::read_to_string(&rulings_path) {
        Ok(rulings) => {
            for n in 1..=8 {
                if !rulings.contains(&format!("## ADR-LEAD-0{n}")) {
                    errs.push(format!("golden_rulings_missing_section: missing ## ADR-LEAD-0{n}"));
                }
            }
            if let Some(root) = repo_root {
                if let Ok(an) = fs::read_to_string(root.join("planning/draft/ASSEMBLY_NOTES.md")) {
                    for phrase in [
                        "`tariff_effectiveness_claim` becomes the TENTH hard-false flag.",
                        "There is no `fpline-survey` crate.",
                        "The accounting CLI noun is `books`,",
                        "6xx (gym) refusals get exit code 7.",
                        "Gym-only verbs outside the gym",
                        "One packet verb.",
                        "`record` becomes the fifth verb class.",
                    ] {
                        if !an.contains(phrase) || !rulings.contains(phrase) {
                            errs.push(format!("golden_rulings_drift: verbatim phrase missing: `{phrase}`"));
                        }
                    }
                }
                if let Ok(r9) = fs::read_to_string(root.join("planning/review/R9_LEAD_DECISIONS.md")) {
                    let p = "L9-03 · ADR-LEAD-08 is allocated (group G, BDF9-42).";
                    if !r9.contains(p) || !rulings.contains(p) {
                        errs.push("golden_rulings_drift: L9-03 verbatim phrase missing".into());
                    }
                }
            }
        }
        Err(e) => errs.push(format!("golden_rulings_read ({}): {e}", rulings_path.display())),
    }
    errs
}

pub(crate) fn scan_workspace_for_covered_crates(root: &Path) -> Vec<String> {
    let mut found = BTreeSet::new();
    let mut files = vec![root.join("Cargo.toml"), root.join("Cargo.lock")];
    if let Ok(entries) = fs::read_dir(root.join("crates")) {
        files.extend(entries.flatten().map(|e| e.path().join("Cargo.toml")).filter(|p| p.is_file()));
    }
    for path in files {
        if let Ok(txt) = fs::read_to_string(path) {
            for line in txt.lines().map(str::trim).filter(|t| !t.starts_with('#')) {
                for c in COVERED_CRATES {
                    if line.contains(&format!("name = \"{c}\"")) || line.starts_with(&format!("{c} "))
                        || line.starts_with(&format!("{c}=")) || line.contains(&format!("package = \"{c}\""))
                    {
                        found.insert((*c).to_owned());
                    }
                }
            }
        }
    }
    found.into_iter().collect()
}

pub(crate) fn evaluate_lane_runner(
    roster_raw: &str,
    roster_label: &str,
    workspace_root: Option<&Path>,
    operator: &str,
    model_family: &str,
    covered_build: bool,
    require_listed: bool,
) -> RunnerGateResult {
    let roster_digest = blake3::prefixed_digest(roster_raw.as_bytes());
    let cov = workspace_root.map(scan_workspace_for_covered_crates).unwrap_or_default();
    let fail = |mode: &str, msg: String| RunnerGateResult {
        admitted: false, mode: mode.into(), roster_digest: roster_digest.clone(),
        covered_crates_found: cov.clone(), diagnostic: Some(msg),
    };
    let roster = match parse_roster_str(roster_raw, roster_label) {
        Ok(r) => r,
        Err(e) => return fail("roster_invalid", e),
    };
    let eval = evaluate_roster(&roster);
    if !eval.admitted {
        return fail("roster_rejected", eval.diagnostics.join("; "));
    }
    if !covered_build && !cov.is_empty() {
        return fail("covered_crates_unclaimed", format!("ci_covered_crate_without_covered_gate: workspace contains {cov:?}"));
    }
    let matched: Vec<_> = roster.runners.iter()
        .filter(|r| r.operator == operator && r.model_family == model_family)
        .collect();
    if covered_build || require_listed {
        if matched.is_empty() {
            return fail("absent_from_roster", format!("ci_runner_absent_from_roster: runner ({operator}, {model_family}) absent from {roster_label}; stopped before compiling covered code"));
        }
        if covered_build {
            let ok = matched.iter().any(|r| r.covered && matches!(eval.verdicts.get(&r.runner_id), Some(RunnerVerdict::AdmittedCovered { .. })));
            if !ok {
                return fail("not_admitted_covered", format!("ci_runner_not_admitted_covered: runner ({operator}, {model_family}) lacks OPEN-001 (b) covered admission"));
            }
            return RunnerGateResult { admitted: true, mode: "admitted_covered".into(), roster_digest, covered_crates_found: cov, diagnostic: None };
        }
    }
    let mode = if matched.is_empty() { "uncovered_m0_no_covered_code" } else { "admitted_uncovered" };
    RunnerGateResult { admitted: true, mode: mode.into(), roster_digest, covered_crates_found: cov, diagnostic: None }
}

pub(crate) fn compute_determinism_digests(
    rev: &str, plan_rev: &str, lock_dig: &str, toolchain: &str,
    declared_profiles: &[String], lanes_dig: &str, rulings_dig: &str,
) -> (String, String) {
    let mut profs = declared_profiles.to_vec();
    profs.sort();
    let exact = blake3::prefixed_digest(format!(
        "fpline.ci.exact/1\nrev={rev}\nplan={plan_rev}\nlock={lock_dig}\ntoolchain={toolchain}\nprofiles={}\nlanes={lanes_dig}\nrulings={rulings_dig}\n",
        profs.join(",")
    ).as_bytes());
    let probe = blake3::prefixed_digest(b"fpline-po-num-3-portable-probe/1");
    let b = 1.5_f64.to_bits().to_le_bytes();
    let bp = blake3::prefixed_digest(format!(
        "fpline.ci.bitwise_portable/1\nexact={exact}\nprobe={probe}\nieee={:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}\n",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
    ).as_bytes());
    (exact, bp)
}

pub(crate) fn render_lane_receipt_json(r: &LaneReceipt) -> String {
    let checks: Vec<String> = r.checks.iter().map(|(k, v)| format!("{}:{}", jstr(k), jstr(v))).collect();
    format!(
        "{{\"schema\":\"fpline.ci_lane_receipt/1\",\"receipt_kind\":\"lane\",\"evidence_class\":{},\"lane_id\":{},\"target\":{},\"mode\":{},\"toolchain\":{},\"candidate_rev\":{},\"plan_rev\":{},\"stack_lock_digest\":{},\"declared_profiles\":{},\"resolved_profiles\":{},\"runner_operator\":{},\"runner_model_family\":{},\"covered_build\":{},\"roster_admitted\":{},\"roster_digest\":{},\"checks\":{{{}}},\"exact_digest\":{},\"bitwise_portable_digest\":{},\"verdict\":{},\"diagnostic\":{}}}",
        jstr(&r.evidence_class), jstr(&r.lane_id), jstr(&r.target), jstr(&r.mode), jstr(&r.toolchain),
        jstr(&r.candidate_rev), jstr(&r.plan_rev), jstr(&r.stack_lock_digest),
        str_array(&r.declared_profiles), str_array(&r.resolved_profiles),
        jstr(&r.runner_operator), jstr(&r.runner_model_family), r.covered_build, r.roster_admitted,
        jstr(&r.roster_digest), checks.join(","), jstr(&r.exact_digest),
        jstr(&r.bitwise_portable_digest), jstr(&r.verdict), opt_str(r.diagnostic.as_deref()),
    )
}

pub(crate) fn render_aggregate_receipt_json(a: &AggregateReceipt) -> String {
    format!(
        "{{\"schema\":\"fpline.ci_aggregate_receipt/1\",\"receipt_kind\":\"aggregate\",\"evidence_class\":{},\"candidate_rev\":{},\"plan_rev\":{},\"stack_lock_digest\":{},\"toolchain\":{},\"declared_profiles\":{},\"resolved_profiles\":{},\"lanes_present\":{},\"lanes_missing\":{},\"exact_digest\":{},\"bitwise_portable_digest\":{},\"qualified\":{},\"verdict\":{},\"diagnostics\":{}}}",
        jstr(&a.evidence_class), jstr(&a.candidate_rev), jstr(&a.plan_rev), jstr(&a.stack_lock_digest),
        jstr(&a.toolchain), str_array(&a.declared_profiles), str_array(&a.resolved_profiles),
        str_array(&a.lanes_present), str_array(&a.lanes_missing),
        opt_str(a.exact_digest.as_deref()), opt_str(a.bitwise_portable_digest.as_deref()),
        a.qualified, jstr(&a.verdict), str_array(&a.diagnostics),
    )
}

fn j_req_str(obj: &BTreeMap<String, Json>, k: &str, label: &str, errs: &mut Vec<String>) -> String {
    match obj.get(k).and_then(Json::as_str) {
        Some(s) if !s.is_empty() => s.to_owned(),
        _ => { errs.push(format!("ci_receipt_missing_field ({label}): required `{k}`")); String::new() }
    }
}

fn j_str_vec(obj: &BTreeMap<String, Json>, k: &str, label: &str, errs: &mut Vec<String>) -> Vec<String> {
    let Some(arr) = obj.get(k).and_then(Json::as_array) else {
        errs.push(format!("ci_receipt_missing_field ({label}): required array `{k}`"));
        return Vec::new();
    };
    arr.iter().filter_map(|v| match v.as_str() {
        Some(s) if !s.is_empty() => Some(s.to_owned()),
        _ => { errs.push(format!("ci_receipt_bad_array ({label}): invalid item in `{k}`")); None }
    }).collect()
}

pub(crate) fn parse_and_validate_lane_receipt(raw: &str, label: &str) -> Result<LaneReceipt, Vec<String>> {
    let doc = json::parse(raw).map_err(|e| vec![format!("ci_receipt_json ({label}): {e}")])?;
    let Some(obj) = doc.as_object() else { return Err(vec![format!("ci_receipt_type ({label}): expected object")]); };
    let mut errs = Vec::new();
    if obj.get("schema").and_then(Json::as_str) != Some("fpline.ci_lane_receipt/1") {
        errs.push(format!("ci_receipt_schema ({label}): expected fpline.ci_lane_receipt/1"));
    }
    if obj.get("receipt_kind").and_then(Json::as_str) != Some("lane") {
        errs.push(format!("ci_receipt_kind ({label}): expected lane"));
    }
    let evidence_class = j_req_str(obj, "evidence_class", label, &mut errs);
    if !matches!(evidence_class.as_str(), "local_synthetic" | "live_ci") {
        errs.push(format!("ci_receipt_evidence_class ({label}): invalid `{evidence_class}`"));
    }
    let lane_id = j_req_str(obj, "lane_id", label, &mut errs);
    let target = j_req_str(obj, "target", label, &mut errs);
    let mode = j_req_str(obj, "mode", label, &mut errs);
    match EXPECTED_LANES.iter().find(|(id, _, _, _)| *id == lane_id.as_str()) {
        None => errs.push(format!("ci_receipt_lane ({label}): unknown lane_id `{lane_id}`")),
        Some((_, t, m, _)) if target != *t || mode != *m => errs.push(format!("ci_receipt_tuple ({label}): `{lane_id}` expects {t}/{m}")),
        _ => {}
    }
    let toolchain = j_req_str(obj, "toolchain", label, &mut errs);
    if toolchain != EXPECTED_TOOLCHAIN {
        errs.push(format!("ci_receipt_toolchain ({label}): expected `{EXPECTED_TOOLCHAIN}`, got `{toolchain}`"));
    }
    let candidate_rev = j_req_str(obj, "candidate_rev", label, &mut errs);
    if candidate_rev.len() < 7 { errs.push(format!("ci_receipt_rev ({label}): candidate_rev too short")); }
    let plan_rev = j_req_str(obj, "plan_rev", label, &mut errs);
    let stack_lock_digest = j_req_str(obj, "stack_lock_digest", label, &mut errs);
    let roster_digest = j_req_str(obj, "roster_digest", label, &mut errs);
    let exact_digest = j_req_str(obj, "exact_digest", label, &mut errs);
    let bitwise_portable_digest = j_req_str(obj, "bitwise_portable_digest", label, &mut errs);
    for (k, v) in [("plan_rev", &plan_rev), ("stack_lock_digest", &stack_lock_digest), ("roster_digest", &roster_digest), ("exact_digest", &exact_digest), ("bitwise_portable_digest", &bitwise_portable_digest)] {
        if !is_valid_blake3_digest(v) { errs.push(format!("ci_receipt_digest ({label}): invalid blake3 `{k}`")); }
    }
    let declared_profiles = j_str_vec(obj, "declared_profiles", label, &mut errs);
    let resolved_profiles = j_str_vec(obj, "resolved_profiles", label, &mut errs);
    if declared_profiles != resolved_profiles || EXPECTED_PROFILES.iter().any(|p| !declared_profiles.iter().any(|x| x == p)) {
        errs.push(format!("ci_receipt_profiles ({label}): declared/resolved profiles invalid"));
    }
    let runner_operator = j_req_str(obj, "runner_operator", label, &mut errs);
    let runner_model_family = j_req_str(obj, "runner_model_family", label, &mut errs);
    let covered_build = obj.get("covered_build").and_then(Json::as_bool).unwrap_or_else(|| { errs.push(format!("ci_receipt_bool ({label}): covered_build")); false });
    let roster_admitted = obj.get("roster_admitted").and_then(Json::as_bool).unwrap_or_else(|| { errs.push(format!("ci_receipt_bool ({label}): roster_admitted")); false });
    let mut checks = BTreeMap::new();
    match obj.get("checks").and_then(Json::as_object) {
        None => errs.push(format!("ci_receipt_checks ({label}): missing checks object")),
        Some(m) => for (k, v) in m {
            match v.as_str() {
                Some(s @ ("PASS" | "FAIL")) => { checks.insert(k.clone(), s.to_owned()); }
                _ => errs.push(format!("ci_receipt_check_val ({label}): `{k}` must be PASS/FAIL")),
            }
        },
    }
    let verdict = j_req_str(obj, "verdict", label, &mut errs);
    if !matches!(verdict.as_str(), "PASS" | "FAIL") { errs.push(format!("ci_receipt_verdict ({label}): expected PASS/FAIL")); }
    if verdict == "PASS" && (!roster_admitted || checks.values().any(|v| v != "PASS")) {
        errs.push(format!("ci_receipt_inconsistent ({label}): verdict PASS requires roster_admitted=true and all checks PASS"));
    }
    if !errs.is_empty() { return Err(errs); }
    Ok(LaneReceipt {
        evidence_class, lane_id, target, mode, toolchain, candidate_rev, plan_rev,
        stack_lock_digest, declared_profiles, resolved_profiles, runner_operator,
        runner_model_family, covered_build, roster_admitted, roster_digest, checks,
        exact_digest, bitwise_portable_digest, verdict,
        diagnostic: obj.get("diagnostic").and_then(Json::as_str).map(str::to_owned),
    })
}

pub(crate) fn aggregate_lane_receipts(receipts_raw: &[(String, String)], lanes: &LanesConfig) -> AggregateReceipt {
    let mut diagnostics = Vec::new();
    let mut by_lane = BTreeMap::new();
    for (label, raw) in receipts_raw {
        match parse_and_validate_lane_receipt(raw, label) {
            Ok(r) => if by_lane.insert(r.lane_id.clone(), r.clone()).is_some() {
                diagnostics.push(format!("ci_agg_duplicate_lane ({label}): duplicate `{}`", r.lane_id));
            },
            Err(es) => diagnostics.extend(es),
        }
    }
    let (mut lanes_present, mut lanes_missing) = (Vec::new(), Vec::new());
    for id in lanes.lanes.keys() {
        if by_lane.contains_key(id) { lanes_present.push(id.clone()); }
        else { lanes_missing.push(id.clone()); diagnostics.push(format!("ci_agg_missing_lane: `{id}` missing")); }
    }
    let first = by_lane.values().next();
    let mut evidence_class = first.map(|r| r.evidence_class.clone()).unwrap_or_default();
    let candidate_rev = first.map(|r| r.candidate_rev.clone()).unwrap_or_default();
    let plan_rev = first.map(|r| r.plan_rev.clone()).unwrap_or_default();
    let stack_lock_digest = first.map(|r| r.stack_lock_digest.clone()).unwrap_or_default();
    let toolchain = first.map(|r| r.toolchain.clone()).unwrap_or_default();
    let declared_profiles = first.map(|r| r.declared_profiles.clone()).unwrap_or_default();
    let resolved_profiles = first.map(|r| r.resolved_profiles.clone()).unwrap_or_default();
    let mut exact_digest = first.map(|r| r.exact_digest.clone());
    let mut bitwise_portable_digest = first.map(|r| r.bitwise_portable_digest.clone());

    for (id, r) in &by_lane {
        if !r.roster_admitted { diagnostics.push(format!("ci_agg_roster_refused: `{id}` not admitted")); }
        if r.verdict != "PASS" { diagnostics.push(format!("ci_agg_lane_failed: `{id}` verdict FAIL")); }
        if r.evidence_class != evidence_class { diagnostics.push(format!("ci_agg_evidence_class_mismatch: `{id}`")); evidence_class = "mixed".into(); }
        if r.candidate_rev != candidate_rev || r.plan_rev != plan_rev || r.stack_lock_digest != stack_lock_digest {
            diagnostics.push(format!("ci_agg_stale_lane: `{id}` rev/plan/lock differs"));
        }
        if r.toolchain != toolchain || r.declared_profiles != declared_profiles || r.resolved_profiles != resolved_profiles {
            diagnostics.push(format!("ci_agg_profile_drift: `{id}` toolchain/profiles differ"));
        }
        if exact_digest.as_deref() != Some(r.exact_digest.as_str()) { diagnostics.push(format!("ci_agg_exact_mismatch: `{id}`")); exact_digest = None; }
        if bitwise_portable_digest.as_deref() != Some(r.bitwise_portable_digest.as_str()) { diagnostics.push(format!("ci_agg_bitwise_mismatch: `{id}`")); bitwise_portable_digest = None; }
    }
    let qualified = diagnostics.is_empty() && lanes_missing.is_empty() && lanes_present.len() == EXPECTED_LANES.len();
    AggregateReceipt {
        evidence_class, candidate_rev, plan_rev, stack_lock_digest, toolchain, declared_profiles,
        resolved_profiles, lanes_present, lanes_missing, exact_digest, bitwise_portable_digest,
        qualified, verdict: if qualified { "PASS".into() } else { "FAIL".into() }, diagnostics,
    }
}

fn synthetic_green_receipt(id: &str, tgt: &str, mode: &str) -> LaneReceipt {
    LaneReceipt {
        evidence_class: "local_synthetic".into(), lane_id: id.into(), target: tgt.into(), mode: mode.into(),
        toolchain: EXPECTED_TOOLCHAIN.into(), candidate_rev: "deadbeef1234".into(),
        plan_rev: format!("blake3:{}", "1".repeat(64)), stack_lock_digest: format!("blake3:{}", "2".repeat(64)),
        declared_profiles: vec!["m0".into(), "m0-kill-fsql".into()], resolved_profiles: vec!["m0".into(), "m0-kill-fsql".into()],
        runner_operator: "owner".into(), runner_model_family: "gemini".into(),
        covered_build: false, roster_admitted: true, roster_digest: format!("blake3:{}", "3".repeat(64)),
        checks: BTreeMap::from([("check-roster".into(), "PASS".into()), ("check-scaffold".into(), "PASS".into())]),
        exact_digest: format!("blake3:{}", "4".repeat(64)), bitwise_portable_digest: format!("blake3:{}", "5".repeat(64)),
        verdict: "PASS".into(), diagnostic: None,
    }
}

pub(crate) fn verify_fixtures_dir(fixture_dir: &Path, lanes: &LanesConfig) -> Result<(usize, usize), Vec<String>> {
    let pinned = verify_pinned_manifest(fixture_dir)?;
    let raw = fs::read_to_string(fixture_dir.join("manifest.json")).map_err(|e| vec![format!("ci_fixture_manifest: {e}")])?;
    let doc = json::parse(&raw).map_err(|e| vec![format!("ci_fixture_manifest: {e}")])?;
    let files = doc.get("files").and_then(Json::as_array).ok_or_else(|| vec!["missing files".into()])?;
    let mut errs = Vec::new();
    for item in files {
        let rel = item.get("path").and_then(Json::as_str).unwrap_or("");
        let kind = item.get("kind").and_then(Json::as_str).unwrap_or("");
        let exp = item.get("expected_verdict").and_then(Json::as_str) == Some("PASS");
        let content = match fs::read_to_string(fixture_dir.join(rel)) { Ok(c) => c, Err(e) => { errs.push(format!("fixture_read ({rel}): {e}")); continue; } };
        let got = match kind {
            "lanes" => validate_lanes_toml(&content, rel).is_ok(),
            "workflow" => validate_workflow_yaml(&content, lanes, rel).is_empty(),
            "adr_single" => validate_single_adr(item.get("adr_id").and_then(Json::as_str).unwrap_or(""), &content).is_empty(),
            "receipt_single" => parse_and_validate_lane_receipt(&content, rel).is_ok(),
            "receipt_aggregate_fail" => {
                let pid = json::parse(&content).ok().and_then(|j| j.get("lane_id").and_then(Json::as_str).map(str::to_owned)).unwrap_or_default();
                let set: Vec<_> = EXPECTED_LANES.iter().map(|(id, t, m, _)| {
                    if *id == pid { (rel.to_owned(), content.clone()) }
                    else { (format!("{id}.json"), render_lane_receipt_json(&synthetic_green_receipt(id, t, m))) }
                }).collect();
                aggregate_lane_receipts(&set, lanes).qualified
            }
            other => { errs.push(format!("fixture_unknown_kind ({rel}): {other}")); continue; }
        };
        if got != exp { errs.push(format!("fixture_verdict_mismatch ({rel}): expected pass={exp}, got pass={got}")); }
    }
    if errs.is_empty() { Ok((pinned, files.len())) } else { Err(errs) }
}

fn emit_result(json_out: bool, label: &str, errs: &[String]) -> ExitCode {
    let ok = errs.is_empty();
    if json_out {
        println!("{{\"check\":\"check-ci\",\"mode\":{},\"verdict\":{},\"diagnostics\":{}}}", jstr(label), jstr(if ok { "PASS" } else { "FAIL" }), str_array(errs));
    } else if ok {
        println!("check-ci ({label}): PASS");
    } else {
        for e in errs { eprintln!("check-ci ({label}): FAIL: {e}"); }
    }
    if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

pub fn run(args: &[String]) -> ExitCode {
    let val_flags: BTreeSet<&str> = [
        "--check-matrix", "--check-adrs", "--emit-receipt", "--validate-receipt", "--aggregate-receipts",
        "--verify-fixtures", "--root", "--lanes", "--workflow", "--golden", "--roster", "--profiles",
        "--stack-lock", "--plan", "--workspace", "--runner-operator", "--runner-model-family",
        "--build-scope", "--lane", "--target", "--mode", "--candidate-rev", "--evidence-class",
        "--checks-file", "--verdict", "--diagnostic", "--out",
    ].into_iter().collect();
    let mut vals: BTreeMap<&str, String> = BTreeMap::new();
    let mut bools: BTreeSet<&str> = BTreeSet::new();
    let mut adr_pair: Option<(String, PathBuf)> = None;
    let mut mode = "";
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "-h" | "--help" => {
                eprintln!("Usage: xtask check-ci [--verify-all | --check-matrix <f> | --check-adrs <d> | --check-adr-file <id> <f> | --check-runner | --emit-receipt <out> | --validate-receipt <f> | --aggregate-receipts <d> | --verify-fixtures <d>] [options]");
                return ExitCode::SUCCESS;
            }
            "--verify-all" | "--check-runner" => { mode = a; }
            "--json" | "--require-listed" => { bools.insert(a); }
            "--check-adr-file" => {
                let (Some(id), Some(p)) = (args.get(i + 1), args.get(i + 2)) else {
                    eprintln!("check-ci: --check-adr-file requires <id> <file>");
                    return ExitCode::from(2);
                };
                mode = a;
                adr_pair = Some((id.clone(), PathBuf::from(p)));
                i += 2;
            }
            f if val_flags.contains(f) => {
                let Some(v) = args.get(i + 1) else { eprintln!("check-ci: {f} requires a value"); return ExitCode::from(2); };
                if matches!(f, "--check-matrix" | "--check-adrs" | "--emit-receipt" | "--validate-receipt" | "--aggregate-receipts" | "--verify-fixtures") { mode = f; }
                vals.insert(f, v.clone());
                i += 1;
            }
            other => { eprintln!("check-ci: unknown argument `{other}`"); return ExitCode::from(2); }
        }
        i += 1;
    }
    if mode.is_empty() { mode = "--verify-all"; }
    let json_out = bools.contains("--json");
    let get = |k: &str, def: &str| vals.get(k).cloned().unwrap_or_else(|| def.to_owned());
    let root = PathBuf::from(get("--root", "."));
    let lanes_p = PathBuf::from(get("--lanes", "docs/delivery/lanes.toml"));
    let wf_p = PathBuf::from(get("--workflow", ".github/workflows/ci.yml"));
    let golden_p = PathBuf::from(get("--golden", "data/golden/bd-008"));
    let roster_p = PathBuf::from(get("--roster", "docs/delivery/roster.toml"));

    match mode {
        "--verify-all" => {
            let mut errs = Vec::new();
            let lp = root.join(&lanes_p);
            let lanes_raw = fs::read_to_string(&lp).unwrap_or_default();
            if lanes_raw.is_empty() { errs.push(format!("ci_lanes_read ({}): missing/empty", lp.display())); }
            if let Ok(gl) = fs::read_to_string(root.join(&golden_p).join("lanes.toml")) {
                if gl != lanes_raw { errs.push("ci_lanes_golden_drift: docs/delivery/lanes.toml != data/golden/bd-008/lanes.toml".into()); }
            }
            match validate_lanes_toml(&lanes_raw, &lp.display().to_string()) {
                Ok(cfg) => match fs::read_to_string(root.join(&wf_p)) {
                    Ok(wf) => errs.extend(validate_workflow_yaml(&wf, &cfg, &wf_p.display().to_string())),
                    Err(e) => errs.push(format!("ci_wf_read: {e}")),
                },
                Err(es) => errs.extend(es),
            }
            errs.extend(validate_adr_dir(&root.join("docs/adr"), &root.join(&golden_p), Some(&root)));
            match fs::read_to_string(root.join(&roster_p)) {
                Ok(rr) => {
                    let g = evaluate_lane_runner(&rr, &roster_p.display().to_string(), Some(&root), "owner", "gemini", false, false);
                    if !g.admitted { if let Some(d) = g.diagnostic { errs.push(d); } }
                }
                Err(e) => errs.push(format!("ci_roster_read: {e}")),
            }
            emit_result(json_out, "verify-all", &errs)
        }
        "--check-matrix" => {
            let lp = PathBuf::from(get("--check-matrix", "docs/delivery/lanes.toml"));
            let mut errs = Vec::new();
            match fs::read_to_string(&lp) {
                Ok(raw) => match validate_lanes_toml(&raw, &lp.display().to_string()) {
                    Ok(cfg) if wf_p.is_file() => match fs::read_to_string(&wf_p) {
                        Ok(wf) => errs.extend(validate_workflow_yaml(&wf, &cfg, &wf_p.display().to_string())),
                        Err(e) => errs.push(format!("ci_wf_read: {e}")),
                    },
                    Ok(_) => {}
                    Err(es) => errs.extend(es),
                },
                Err(e) => errs.push(format!("ci_lanes_read: {e}")),
            }
            emit_result(json_out, "check-matrix", &errs)
        }
        "--check-adrs" => emit_result(json_out, "check-adrs", &validate_adr_dir(Path::new(&get("--check-adrs", "docs/adr")), &golden_p, Some(&root))),
        "--check-adr-file" => {
            let Some((id, p)) = adr_pair else { return ExitCode::from(2); };
            let errs = fs::read_to_string(&p).map(|t| validate_single_adr(&id, &t)).unwrap_or_else(|e| vec![format!("adr_read: {e}")]);
            emit_result(json_out, "check-adr-file", &errs)
        }
        "--check-runner" => {
            let covered = match get("--build-scope", "uncovered").as_str() {
                "covered" => true, "uncovered" => false,
                other => { eprintln!("check-ci: invalid --build-scope `{other}`"); return ExitCode::from(2); }
            };
            let raw = match fs::read_to_string(&roster_p) { Ok(s) => s, Err(e) => return emit_result(json_out, "check-runner", &[format!("ci_roster_read: {e}")]) };
            let ws = vals.get("--workspace").map(PathBuf::from);
            let res = evaluate_lane_runner(&raw, &roster_p.display().to_string(), ws.as_deref(), &get("--runner-operator", ""), &get("--runner-model-family", ""), covered, bools.contains("--require-listed"));
            if json_out {
                println!("{{\"check\":\"check-ci\",\"mode\":\"check-runner\",\"admitted\":{},\"admission_mode\":{},\"roster_digest\":{},\"covered_crates\":{},\"verdict\":{},\"diagnostic\":{}}}",
                    res.admitted, jstr(&res.mode), jstr(&res.roster_digest), str_array(&res.covered_crates_found),
                    jstr(if res.admitted { "PASS" } else { "FAIL" }), opt_str(res.diagnostic.as_deref()));
            } else if res.admitted { println!("check-ci (check-runner): PASS ({})", res.mode); }
            else { eprintln!("check-ci (check-runner): FAIL: {}", res.diagnostic.as_deref().unwrap_or("rejected")); }
            if res.admitted { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        "--emit-receipt" => {
            let out_p = PathBuf::from(get("--emit-receipt", ""));
            let covered = get("--build-scope", "uncovered") == "covered";
            let roster_raw = fs::read_to_string(&roster_p).unwrap_or_default();
            let gate = evaluate_lane_runner(&roster_raw, &roster_p.display().to_string(), Some(&root), &get("--runner-operator", ""), &get("--runner-model-family", ""), covered, bools.contains("--require-listed"));
            let profiles_raw = match fs::read_to_string(get("--profiles", "registries/build_profiles.toml")) {
                Ok(s) => s, Err(e) => return emit_result(json_out, "emit-receipt", &[format!("ci_profiles_read: {e}")]),
            };
            let declared_profiles = match toml_lite::parse(&profiles_raw) {
                Ok(d) => d.root.get("profile").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_table()?.get("id")?.as_str().map(str::to_owned)).collect::<Vec<_>>()).unwrap_or_default(),
                Err(e) => return emit_result(json_out, "emit-receipt", &[format!("ci_profiles_parse: {e}")]),
            };
            let plan_rev = blake3::prefixed_digest(&fs::read(get("--plan", "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md")).unwrap_or_default());
            let lock_dig = blake3::prefixed_digest(&fs::read(get("--stack-lock", "franken-stack.lock")).unwrap_or_default());
            let lanes_dig = blake3::prefixed_digest(&fs::read(&lanes_p).unwrap_or_default());
            let rulings_dig = blake3::prefixed_digest(&fs::read(golden_p.join("lead-rulings.md")).unwrap_or_default());
            let rev = get("--candidate-rev", "0000000");
            let (exact_digest, bitwise_portable_digest) = compute_determinism_digests(&rev, &plan_rev, &lock_dig, EXPECTED_TOOLCHAIN, &declared_profiles, &lanes_dig, &rulings_dig);
            let mut checks = BTreeMap::new();
            if let Some(cf) = vals.get("--checks-file") {
                if let Ok(txt) = fs::read_to_string(cf) {
                    for (k, v) in txt.lines().filter_map(|l| l.trim().split_once('=')) {
                        if matches!(v, "PASS" | "FAIL") { checks.insert(k.to_owned(), v.to_owned()); }
                    }
                }
            }
            let final_v = if !gate.admitted || checks.values().any(|v| v != "PASS") || get("--verdict", "PASS") != "PASS" { "FAIL" } else { "PASS" };
            let r = LaneReceipt {
                evidence_class: get("--evidence-class", "local_synthetic"), lane_id: get("--lane", ""),
                target: get("--target", ""), mode: get("--mode", ""), toolchain: EXPECTED_TOOLCHAIN.into(),
                candidate_rev: rev, plan_rev, stack_lock_digest: lock_dig,
                declared_profiles: declared_profiles.clone(), resolved_profiles: declared_profiles,
                runner_operator: get("--runner-operator", ""), runner_model_family: get("--runner-model-family", ""),
                covered_build: covered, roster_admitted: gate.admitted, roster_digest: gate.roster_digest,
                checks, exact_digest, bitwise_portable_digest, verdict: final_v.into(),
                diagnostic: vals.get("--diagnostic").cloned().or(gate.diagnostic),
            };
            let rendered = render_lane_receipt_json(&r);
            if let Err(e) = parse_and_validate_lane_receipt(&rendered, "emitted") { return emit_result(json_out, "emit-receipt", &e); }
            if let Some(p) = out_p.parent() { if !p.as_os_str().is_empty() { let _ = fs::create_dir_all(p); } }
            if let Err(e) = fs::write(&out_p, format!("{rendered}\n")) { return emit_result(json_out, "emit-receipt", &[format!("ci_receipt_write: {e}")]); }
            if json_out { println!("{rendered}"); } else { println!("check-ci: wrote {} ({final_v})", out_p.display()); }
            ExitCode::SUCCESS
        }
        "--validate-receipt" => {
            let p = PathBuf::from(get("--validate-receipt", ""));
            let errs = fs::read_to_string(&p).map(|r| parse_and_validate_lane_receipt(&r, &p.display().to_string()).err().unwrap_or_default()).unwrap_or_else(|e| vec![format!("ci_receipt_read: {e}")]);
            emit_result(json_out, "validate-receipt", &errs)
        }
        "--aggregate-receipts" => {
            let dir = PathBuf::from(get("--aggregate-receipts", ""));
            let cfg = match fs::read_to_string(&lanes_p).map_err(|e| vec![format!("ci_lanes_read: {e}")]).and_then(|s| validate_lanes_toml(&s, &lanes_p.display().to_string())) {
                Ok(c) => c, Err(es) => return emit_result(json_out, "aggregate-receipts", &es),
            };
            let entries = match fs::read_dir(&dir) { Ok(e) => e, Err(e) => return emit_result(json_out, "aggregate-receipts", &[format!("ci_agg_read_dir: {e}")]) };
            let mut paths: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path())
                .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json") && p.file_name().and_then(|s| s.to_str()) != Some("aggregate.json"))
                .collect();
            paths.sort();
            let receipts: Vec<_> = paths.into_iter().filter_map(|p| fs::read_to_string(&p).ok().map(|s| (p.display().to_string(), s))).collect();
            let agg = aggregate_lane_receipts(&receipts, &cfg);
            let rendered = render_aggregate_receipt_json(&agg);
            if let Some(out) = vals.get("--out") { let _ = fs::write(out, format!("{rendered}\n")); }
            if json_out { println!("{rendered}"); }
            else if agg.qualified { println!("check-ci (aggregate): PASS (4/4 lanes qualified)"); }
            else { for d in &agg.diagnostics { eprintln!("check-ci (aggregate): FAIL: {d}"); } }
            if agg.qualified { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        "--verify-fixtures" => {
            let fdir = PathBuf::from(get("--verify-fixtures", ""));
            let cfg = match fs::read_to_string(&lanes_p).map_err(|e| vec![format!("ci_lanes_read: {e}")]).and_then(|s| validate_lanes_toml(&s, &lanes_p.display().to_string())) {
                Ok(c) => c, Err(es) => return emit_result(json_out, "verify-fixtures", &es),
            };
            match verify_fixtures_dir(&fdir, &cfg) {
                Ok((pinned, cases)) => {
                    if json_out { println!("{{\"check\":\"check-ci\",\"mode\":\"verify-fixtures\",\"pinned\":{pinned},\"cases\":{cases},\"verdict\":\"PASS\"}}"); }
                    else { println!("check-ci (verify-fixtures): PASS (pinned={pinned}, cases={cases})"); }
                    ExitCode::SUCCESS
                }
                Err(es) => emit_result(json_out, "verify-fixtures", &es),
            }
        }
        _ => ExitCode::from(2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().expect("workspace root").to_path_buf()
    }

    fn load_live_lanes() -> LanesConfig {
        let raw = fs::read_to_string(repo_root().join("docs/delivery/lanes.toml")).expect("read lanes.toml");
        validate_lanes_toml(&raw, "docs/delivery/lanes.toml").expect("valid live lanes")
    }

    fn four_green_receipts() -> Vec<(String, String)> {
        EXPECTED_LANES.iter().map(|(id, tgt, mode, _)| {
            (format!("{id}.json"), render_lane_receipt_json(&synthetic_green_receipt(id, tgt, mode)))
        }).collect()
    }

    fn assert_no_product_refusal(diags: &[String]) {
        let prefix = ["FPLINE", "REF", ""].join("-");
        for d in diags { assert!(!d.contains(&prefix), "CI diagnostic leaked product refusal code: {d}"); }
    }

    #[test]
    fn ci_matrix_four_tuples() {
        let cfg = load_live_lanes();
        assert_eq!(cfg.lanes.len(), 4);
        for (id, tgt, mode, _) in EXPECTED_LANES {
            let l = cfg.lanes.get(*id).expect("lane present");
            assert_eq!((l.target.as_str(), l.mode.as_str()), (*tgt, *mode));
        }
        let wf = fs::read_to_string(repo_root().join(".github/workflows/ci.yml")).expect("read ci.yml");
        assert!(validate_workflow_yaml(&wf, &cfg, ".github/workflows/ci.yml").is_empty());
    }

    #[test]
    fn ci_matrix_missing_release() {
        let raw = fs::read_to_string(repo_root().join("data/fixtures/bd-008/lanes_missing_l4.toml")).expect("fixture");
        let errs = validate_lanes_toml(&raw, "lanes_missing_l4.toml").expect_err("must fail without L4");
        assert!(errs.iter().any(|e| e.contains("L4")));
        assert_no_product_refusal(&errs);

        let cfg = load_live_lanes();
        let mut three = four_green_receipts();
        three.retain(|(name, _)| !name.starts_with("L4"));
        let agg = aggregate_lane_receipts(&three, &cfg);
        assert!(!agg.qualified && agg.verdict == "FAIL" && agg.lanes_missing == vec!["L4"]);
        assert_no_product_refusal(&agg.diagnostics);
    }

    #[test]
    fn lead_adr_return_to_service() {
        let raw = fs::read_to_string(repo_root().join("data/fixtures/bd-008/adr_lead_01_bad_rts.md")).expect("fixture");
        let errs = validate_single_adr("ADR-LEAD-01", &raw);
        assert!(errs.iter().any(|e| e.contains("adr_lead_01_forbidden_rts_authorized")));
        assert_no_product_refusal(&errs);
    }

    #[test]
    fn lead_adr_6xx_exit() {
        let raw = fs::read_to_string(repo_root().join("data/fixtures/bd-008/adr_lead_04_bad_exit3.md")).expect("fixture");
        let errs = validate_single_adr("ADR-LEAD-04", &raw);
        assert!(errs.iter().any(|e| e.contains("adr_lead_04_wrong_exit_code")));
        assert_no_product_refusal(&errs);
    }

    #[test]
    fn lead_adr_305() {
        let raw = fs::read_to_string(repo_root().join("data/fixtures/bd-008/adr_lead_05_bad_dedicated_code.md")).expect("fixture");
        let errs = validate_single_adr("ADR-LEAD-05", &raw);
        assert!(errs.iter().any(|e| e.contains("adr_lead_05_dedicated_code_forbidden")));
        assert_no_product_refusal(&errs);
    }

    #[test]
    fn adr_provenance() {
        let f3 = fs::read_to_string(repo_root().join("data/fixtures/bd-008/adr_lead_03_missing_provenance.md")).expect("f3");
        let e3 = validate_single_adr("ADR-LEAD-03", &f3);
        assert!(e3.iter().any(|e| e.contains("adr_provenance_missing")));
        assert_no_product_refusal(&e3);

        let f8 = fs::read_to_string(repo_root().join("data/fixtures/bd-008/adr_lead_08_missing_l9_03.md")).expect("f8");
        let e8 = validate_single_adr("ADR-LEAD-08", &f8);
        assert!(e8.iter().any(|e| e.contains("adr_provenance_missing")));
        assert_no_product_refusal(&e8);
    }

    #[test]
    fn rng_adr_fields() {
        let raw = fs::read_to_string(repo_root().join("data/fixtures/bd-008/adr_rng_01_missing_truncation.md")).expect("fixture");
        let errs = validate_single_adr("ADR-RNG-01", &raw);
        assert!(errs.iter().any(|e| e.contains("truncation")));
        assert_no_product_refusal(&errs);
    }

    #[test]
    fn receipt_labels() {
        let raw = fs::read_to_string(repo_root().join("data/fixtures/bd-008/receipt_missing_toolchain.json")).expect("fixture");
        let errs = parse_and_validate_lane_receipt(&raw, "receipt_missing_toolchain.json").expect_err("must reject missing toolchain");
        assert!(errs.iter().any(|e| e.contains("toolchain")));
        assert_no_product_refusal(&errs);
    }

    #[test]
    fn lane_roster_first() {
        let roster = fs::read_to_string(repo_root().join("docs/delivery/roster.toml")).expect("roster");
        let gate = evaluate_lane_runner(&roster, "roster.toml", Some(&repo_root()), "unlisted-party", "unknown-model", true, true);
        assert!(!gate.admitted);
        let diag = gate.diagnostic.expect("diagnostic");
        assert!(diag.contains("ci_runner_absent_from_roster"));
        assert_no_product_refusal(&[diag]);

        let cfg = load_live_lanes();
        let bad_l1 = fs::read_to_string(repo_root().join("data/fixtures/bd-008/receipt_unadmitted_runner.json")).expect("fixture");
        let mut receipts = four_green_receipts();
        receipts[0] = ("L1.json".into(), bad_l1);
        let agg = aggregate_lane_receipts(&receipts, &cfg);
        assert!(!agg.qualified && agg.diagnostics.iter().any(|d| d.contains("ci_agg_roster_refused")));
        assert_no_product_refusal(&agg.diagnostics);
    }

    #[test]
    fn metamorphic_matrix_reorder_preserves_identity() {
        let live = load_live_lanes();
        let raw = fs::read_to_string(repo_root().join("data/fixtures/bd-008/lanes_reordered.toml")).expect("fixture");
        assert_eq!(live.lanes, validate_lanes_toml(&raw, "lanes_reordered.toml").expect("valid").lanes);
    }

    #[test]
    fn metamorphic_removing_any_lane_disqualifies_aggregate() {
        let cfg = load_live_lanes();
        let full = four_green_receipts();
        assert!(aggregate_lane_receipts(&full, &cfg).qualified);
        for drop_idx in 0..4 {
            let subset: Vec<_> = full.iter().enumerate().filter(|(i, _)| *i != drop_idx).map(|(_, v)| v.clone()).collect();
            let agg = aggregate_lane_receipts(&subset, &cfg);
            assert!(!agg.qualified && agg.lanes_missing.len() == 1);
            assert_no_product_refusal(&agg.diagnostics);
        }
    }

    #[test]
    fn metamorphic_rerun_green_lane_same_digests() {
        let d1 = compute_determinism_digests("abc1234", "blake3:1", "blake3:2", EXPECTED_TOOLCHAIN, &["m0".into(), "m0-kill-fsql".into()], "blake3:3", "blake3:4");
        let d2 = compute_determinism_digests("abc1234", "blake3:1", "blake3:2", EXPECTED_TOOLCHAIN, &["m0-kill-fsql".into(), "m0".into()], "blake3:3", "blake3:4");
        assert_eq!(d1, d2);
        assert!(is_valid_blake3_digest(&d1.0) && is_valid_blake3_digest(&d1.1));
    }

    #[test]
    fn seeded_l3_failure_and_stale_lock_block_aggregate() {
        let cfg = load_live_lanes();
        let mut r1 = four_green_receipts();
        r1[2] = ("L3.json".into(), fs::read_to_string(repo_root().join("data/fixtures/bd-008/receipt_l3_seeded_fail.json")).expect("l3"));
        let a1 = aggregate_lane_receipts(&r1, &cfg);
        assert!(!a1.qualified && a1.diagnostics.iter().any(|d| d.contains("ci_agg_lane_failed")));
        assert_no_product_refusal(&a1.diagnostics);

        let mut r2 = four_green_receipts();
        r2[1] = ("L2.json".into(), fs::read_to_string(repo_root().join("data/fixtures/bd-008/receipt_l2_stale_lock.json")).expect("l2"));
        let a2 = aggregate_lane_receipts(&r2, &cfg);
        assert!(!a2.qualified && a2.diagnostics.iter().any(|d| d.contains("ci_agg_stale_lane")));
        assert_no_product_refusal(&a2.diagnostics);
    }

    #[test]
    fn workflow_negatives_and_covered_crate_guard() {
        let cfg = load_live_lanes();
        let e_cd = validate_workflow_yaml(
            &fs::read_to_string(repo_root().join("data/fixtures/bd-008/ci_missing_cargo_deny_guard.yml")).expect("wf1"),
            &cfg, "ci_missing_cargo_deny_guard.yml",
        );
        assert_eq!(e_cd.len(), 1, "expected only cargo-deny guard error, got: {e_cd:?}");
        assert!(e_cd[0].contains("ci_wf_cargo_deny_require"));
        assert_no_product_refusal(&e_cd);

        let e_ro = validate_workflow_yaml(
            &fs::read_to_string(repo_root().join("data/fixtures/bd-008/ci_roster_after_test.yml")).expect("wf2"),
            &cfg, "ci_roster_after_test.yml",
        );
        assert_eq!(e_ro.len(), 1, "expected only roster-order error, got: {e_ro:?}");
        assert!(e_ro[0].contains("ci_wf_roster_order"));
        assert_no_product_refusal(&e_ro);

        let mut wf_cov = fs::read_to_string(repo_root().join(".github/workflows/ci.yml")).expect("live wf");
        wf_cov.push_str("\n      - run: cargo build -p asupersync\n");
        let e_cov = validate_workflow_yaml(&wf_cov, &cfg, "seeded_covered_wf.yml");
        assert_eq!(e_cov.len(), 1, "expected only covered-build error, got: {e_cov:?}");
        assert!(e_cov[0].contains("ci_wf_covered_build"));
        assert_no_product_refusal(&e_cov);

        let tmp = std::env::temp_dir().join(format!("fpline_bd008_cov_{}", std::process::id()));
        let _ = fs::create_dir_all(&tmp);
        fs::write(tmp.join("Cargo.lock"), "[[package]]\nname = \"asupersync\"\nversion = \"0.7.0\"\n").expect("write");
        let roster = fs::read_to_string(repo_root().join("docs/delivery/roster.toml")).expect("roster");
        let gate = evaluate_lane_runner(&roster, "roster.toml", Some(&tmp), "owner", "gemini", false, false);
        assert!(!gate.admitted && gate.covered_crates_found.contains(&"asupersync".to_owned()));
        assert!(gate.diagnostic.as_deref().unwrap_or("").contains("ci_covered_crate_without_covered_gate"));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn live_repo_ci_adrs_golden_and_fixtures_clean() {
        let root = repo_root();
        let cfg = load_live_lanes();
        let adr_errs = validate_adr_dir(&root.join("docs/adr"), &root.join("data/golden/bd-008"), Some(&root));
        assert!(adr_errs.is_empty(), "live ADR/golden errs: {adr_errs:?}");
        let (pinned, cases) = verify_fixtures_dir(&root.join("data/fixtures/bd-008"), &cfg).expect("fixture suite clean");
        assert_eq!((pinned, cases), (14, 14));
    }
}
