#![forbid(unsafe_code)]

//! BD-008 CI determinism lane matrix (L1-L4), ADR governance, roster-first gate,
//! and BDF-010 lane/aggregate receipt validator (`xtask check-ci`).
//!
//! Pre-product CI diagnostic check only: never emits product refusal codes.
//! Reuses shared `crate::{hash, json, toml_lite, check_deps, check_roster, check_scaffold}`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use crate::check_deps::{parse_build_profiles_toml, parse_cargo_metadata_json};
use crate::check_layers::visible_markdown_lines;
use crate::check_roster::{evaluate_roster, parse_roster_str, RunnerVerdict};
use crate::check_scaffold::EXPECTED_TOOLCHAIN;
use crate::check_security::{CARGO_METADATA_ONLINE_TIMEOUT, ProcessIo, parse_fuzz_registry, timed_output, verify_target_corpus_on_disk};
use crate::hash::{blake3, is_valid_blake3_digest, is_valid_sha256_digest};
use crate::json::{self, escape_str as jstr, opt_str, str_array, Json};
use crate::toml_lite::{self, Value};

mod core_evidence;
mod dsr_evidence;
mod dsr_lanes;
mod formats_evidence;
mod profile_receipts;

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
const EXPECTED_REQUIRED_CHECKS: &[&str] = &[
    "check-roster", "check-scaffold", "check-contract", "check-budgets",
    "check-layers", "check-scope", "check-deps", "check-stack-lock",
    "check-cx", "check-names", "check-lifts", "check-flags", "check-claims", "check-ci",
];
const COVERED_PREFIXES: &[&str] = &["asupersync", "fsqlite", "frankensim"];
const WORKSPACE_CLIPPY_COMMAND: &str = "cargo clippy --locked --workspace --all-targets -- -D warnings";
const CODEC_FUZZ_CHECK_COMMAND: &str = "cargo check --locked --manifest-path crates/fpline-formats/fuzz/Cargo.toml --all-targets";
const FORMATS_PROBE_COMMAND: &str = r#"cargo test --locked --target "${{ matrix.target }}" ${{ matrix.cargo_flag }} -p fpline-formats --test e2e_bd_013 -- --exact e2e_bd_013_formats_codec"#;
const FOUNDATION_TEST_COMMAND: &str = r#"cargo test --locked --no-fail-fast --target "${{ matrix.target }}" ${{ matrix.cargo_flag }} -p fpline-registry -p fpline-envelope -p fpline-claim -p fpline-authz -p fpline-forecast -p fpline-verbs -p fpline-cli -p fpline-xbrl -p fpline-harvest -p fpline-filing -p fpline-cos -p fpline-tariff -p fpline-regscreen -p fpline-ratebase -p fpline-crosswalk -p fpline-coupon --features fpline-coupon/m0-ratebase"#;
const XTASK_TEST_COMMAND: &str = r#"cargo test --locked --target "${{ matrix.target }}" ${{ matrix.cargo_flag }} -p xtask"#;
const VALIDATE_LANE_COMMAND: &str = r#""${XTASK_BIN}" check-ci --validate-receipt "ci-receipts/${{ matrix.lane_id }}.json" --json"#;
const VALIDATE_LANE_CONDITION: &str = "always() && steps.lane_receipt.outcome == 'success'";
const PLAN_PATH: &str = "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md";
const STACK_LOCK_PATH: &str = "franken-stack.lock";
const LANE_RESULT_ARG: &str = r#"--lane-job-result "${{ needs.lane.result }}" \"#;
const PLAN_LINT_RESULT_ARG: &str = r#"--plan-lint-result "${{ needs.plan_lint.result }}" \"#;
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
    pub(crate) derived_covered: bool,
    pub(crate) roster_digest: String,
    pub(crate) covered_crates_found: Vec<String>,
    pub(crate) diagnostic: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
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
    pub(crate) resolved_profiles: Option<Vec<String>>,
    pub(crate) runner_operator: String,
    pub(crate) runner_model_family: String,
    pub(crate) covered_build: bool,
    pub(crate) roster_admitted: bool,
    pub(crate) roster_digest: String,
    dsr_config_digest: Option<String>,
    core_summary_digest: Option<String>,
    formats_summary_digest: Option<String>,
    pub(crate) checks: BTreeMap<String, String>,
    pub(crate) check_layers_receipt_digest: Option<String>,
    profile_receipts: Option<profile_receipts::Evidence>,
    pub(crate) exact_digest: Option<String>,
    pub(crate) bitwise_portable_digest: Option<String>,
    pub(crate) formats_output_digest: Option<String>,
    pub(crate) verdict: String,
    pub(crate) diagnostic: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AggregateReceipt {
    pub(crate) evidence_class: String,
    pub(crate) candidate_rev: String,
    pub(crate) plan_rev: String,
    pub(crate) stack_lock_digest: String,
    pub(crate) toolchain: String,
    pub(crate) declared_profiles: Vec<String>,
    pub(crate) resolved_profiles: Vec<String>,
    inactive_profiles: BTreeMap<String, Json>,
    profiles_digest: Option<String>,
    pub(crate) lanes_present: Vec<String>,
    pub(crate) lanes_missing: Vec<String>,
    dsr_config_digests: BTreeMap<String, String>,
    dsr_run_evidence: BTreeMap<String, Json>,
    pub(crate) exact_digest: Option<String>,
    pub(crate) bitwise_portable_digest: Option<String>,
    pub(crate) formats_output_digest: Option<String>,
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

pub(crate) fn is_covered_package_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    COVERED_PREFIXES.iter().any(|p| {
        lower == *p
            || lower.strip_prefix(p).is_some_and(|rest| rest.starts_with('-') || rest.starts_with('_'))
    })
}

pub(crate) fn strip_yaml_comments(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for line in raw.lines() {
        let mut in_single = false;
        let mut in_double = false;
        let mut escaped = false;
        let mut prev_ws = true;
        let mut cut = line.len();
        for (idx, ch) in line.char_indices() {
            if in_double {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    in_double = false;
                }
                prev_ws = false;
                continue;
            }
            if in_single {
                if ch == '\'' {
                    in_single = false;
                }
                prev_ws = false;
                continue;
            }
            match ch {
                '"' => { in_double = true; prev_ws = false; }
                '\'' => { in_single = true; prev_ws = false; }
                '#' if prev_ws => { cut = idx; break; }
                c if c.is_whitespace() => { prev_ws = true; }
                _ => { prev_ws = false; }
            }
        }
        out.push_str(line[..cut].trim_end());
        out.push('\n');
    }
    out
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
    if doc.root.get("covered_build_required").and_then(Value::as_bool) != Some(true) {
        errs.push(format!("ci_lanes_covered_required ({label}): M0 lanes require covered-build admission"));
    }
    let declared_profiles = toml_str_vec(&doc.root, "declared_profiles");
    for p in EXPECTED_PROFILES {
        if !declared_profiles.iter().any(|x| x == p) {
            errs.push(format!("ci_lanes_profile_missing ({label}): missing `{p}`"));
        }
    }
    let required_checks = toml_str_vec(&doc.root, "required_checks");
    for req in EXPECTED_REQUIRED_CHECKS {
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
            if let Some((_, host)) = dsr_lanes::native_runner(target)
                && toml_str(t, "dsr_host") != host
            {
                errs.push(format!("ci_lanes_dsr_host ({label}): lane `{id}` must name its native host `{host}`"));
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

fn trim_yaml_scalar(s: &str) -> &str {
    let t = s.trim();
    if t.len() >= 2 && ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\''))) {
        &t[1..t.len() - 1]
    } else {
        t
    }
}

fn workflow_node_value(mut value: &str) -> &str {
    // Tags and anchors can precede escaped keys and collection openers. Skip
    // their prefixes only when checking for unsupported forms.
    while value.starts_with(['!', '&']) {
        let Some((_, rest)) = value.split_once(char::is_whitespace) else { break };
        value = rest.trim_start();
    }
    value
}

/// Extracts the `aggregate:` job byte span under top-level `jobs:` and parses its direct
/// `needs:` property whether written as a YAML flow sequence (`needs: [lane, plan_lint]`),
/// a scalar (`needs: lane`), or a YAML block sequence (`needs:\n  - lane\n  - plan_lint`).
///
/// Strict YAML indentation scoping:
/// - `jobs:` must sit at top-level indent 0;
/// - `aggregate:` must sit at the direct job indent (the first non-empty child indent under `jobs:`);
/// - `needs:` must sit at the direct property indent of `aggregate:` (the first non-empty child
///   indent under `aggregate:`), so nested step scripts/mappings cannot forge `aggregate:` or `needs:`.
pub(crate) fn parse_aggregate_job_needs(clean: &str) -> Option<(usize, usize, Vec<String>)> {
    match parse_workflow_job(clean, "aggregate")? {
        WorkflowJob::Block { start, end, needs } => Some((start, end, needs)),
        WorkflowJob::Flow { .. } => None,
    }
}

enum WorkflowJob {
    Block { start: usize, end: usize, needs: Vec<String> },
    Flow { line: usize },
}

fn parse_workflow_job(clean: &str, job: &str) -> Option<WorkflowJob> {
    let mut lines: Vec<(usize, usize, &str)> = Vec::new();
    let mut off = 0usize;
    for raw_line in clean.split_inclusive('\n') {
        let content = raw_line.trim_end_matches(['\r', '\n']);
        let indent = content.bytes().take_while(|b| *b == b' ').count();
        lines.push((off, indent, content));
        off += raw_line.len();
    }

    let mut in_jobs = false;
    let mut jobs_indent = 0usize;
    let mut job_indent: Option<usize> = None;
    let mut agg_line_idx: Option<usize> = None;
    let mut agg_indent = 0usize;
    let mut agg_end = clean.len();

    for (idx, &(byte_off, indent, content)) in lines.iter().enumerate() {
        let trimmed = content.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !in_jobs {
            if indent == 0 && trimmed == "jobs:" {
                in_jobs = true;
                jobs_indent = indent;
            }
            continue;
        }
        if agg_line_idx.is_some() {
            if indent <= agg_indent {
                agg_end = byte_off;
                break;
            }
        } else {
            if indent <= jobs_indent {
                break;
            }
            let direct_job_indent = *job_indent.get_or_insert(indent);
            if indent == direct_job_indent {
                if trimmed.strip_suffix(':') == Some(job) {
                    agg_line_idx = Some(idx);
                    agg_indent = indent;
                } else if let Some((key, value)) = trimmed.split_once(':')
                    && trim_yaml_scalar(key) == job && workflow_node_value(value.trim_start()).starts_with(['{', '['])
                {
                    return Some(WorkflowJob::Flow { line: idx + 1 });
                }
            }
        }
    }

    let start_idx = agg_line_idx?;
    let agg_start = lines[start_idx].0;
    let mut prop_indent: Option<usize> = None;
    let mut needs = Vec::new();
    let mut idx = start_idx + 1;
    while idx < lines.len() && lines[idx].0 < agg_end {
        let (_, indent, content) = lines[idx];
        let trimmed = content.trim();
        if trimmed.is_empty() {
            idx += 1;
            continue;
        }
        let direct_prop_indent = *prop_indent.get_or_insert(indent);
        if indent == direct_prop_indent
            && let Some(rest_raw) = trimmed.strip_prefix("needs:")
            && (rest_raw.is_empty() || rest_raw.starts_with([' ', '\t']))
        {
            let rest = rest_raw.trim();
            if let Some(inner) = rest.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
                for item in inner.split(',') {
                    let v = trim_yaml_scalar(item);
                    if !v.is_empty() {
                        needs.push(v.to_owned());
                    }
                }
            } else if !rest.is_empty() {
                let v = trim_yaml_scalar(rest);
                if !v.is_empty() {
                    needs.push(v.to_owned());
                }
            } else {
                let needs_indent = indent;
                let mut j = idx + 1;
                while j < lines.len() && lines[j].0 < agg_end {
                    let (_, item_indent, item_content) = lines[j];
                    let item_trim = item_content.trim();
                    if item_trim.is_empty() {
                        j += 1;
                        continue;
                    }
                    if item_indent < needs_indent {
                        break;
                    }
                    if let Some(val_raw) = item_trim.strip_prefix("- ") {
                        let v = trim_yaml_scalar(val_raw);
                        if !v.is_empty() {
                            needs.push(v.to_owned());
                        }
                        j += 1;
                    } else {
                        break;
                    }
                }
            }
            break;
        }
        idx += 1;
    }

    Some(WorkflowJob::Block { start: agg_start, end: agg_end, needs })
}

pub(crate) fn validate_workflow_yaml(raw: &str, lanes: &LanesConfig, label: &str) -> Vec<String> {
    let clean = strip_yaml_comments(raw);
    let mut errs = Vec::new();
    for (code, tok) in [
        ("ci_wf_permissions", "contents: read"),
        ("ci_wf_toolchain", EXPECTED_TOOLCHAIN),
        ("ci_wf_fail_fast_false", "fail-fast: false"),
        ("ci_wf_cargo_deny_require", "BD004_REQUIRE_CARGO_DENY: \"1\""),
        ("ci_wf_cargo_deny_ver", "CARGO_DENY_VERSION: \"0.20.2\""),
        ("ci_wf_covered_false", "COVERED_BUILD: \"false\""),
        ("ci_wf_emit_receipt", "--emit-receipt"),
        ("ci_wf_ka_sub_12_probe", "bd012_probe_ka_sub_12"),
        ("ci_wf_ka_sub_12_flag", "--ka-sub-12-digest"),
        ("ci_wf_fpline_core_test", "-p fpline-core"),
        ("ci_wf_clippy", WORKSPACE_CLIPPY_COMMAND),
        ("ci_wf_fuzz_check", CODEC_FUZZ_CHECK_COMMAND),
        ("ci_wf_aggregate_cmd", "--aggregate-receipts"),
    ] {
        if !clean.contains(tok) {
            errs.push(format!("{code} ({label}): missing `{tok}`"));
        }
    }
    if clean.matches("COVERED_BUILD").count() < 2 {
        errs.push(format!("ci_wf_covered_dead_env ({label}): COVERED_BUILD must be wired into runner/receipt gates, not left dead"));
    }
    match parse_aggregate_job_needs(&clean) {
        None => {
            errs.push(format!("ci_wf_aggregate_job ({label}): missing `aggregate` job under `jobs:`"));
        }
        Some((agg_start, agg_end, needs)) => {
            let has_lane = needs.iter().any(|n| n == "lane");
            let has_plan_lint = needs.iter().any(|n| n == "plan_lint");
            if !has_lane || !has_plan_lint {
                errs.push(format!(
                    "ci_wf_aggregate_job ({label}): aggregate job `needs` must include both `lane` and `plan_lint`, got {needs:?}"
                ));
            }
            let agg_sec = &clean[agg_start..agg_end];
            let has_success = agg_sec.contains("'success'") || agg_sec.contains("\"success\"");
            let forwards_results = [LANE_RESULT_ARG, PLAN_LINT_RESULT_ARG].iter()
                .all(|arg| agg_sec.lines().any(|line| line.trim() == *arg));
            let legacy_gates_results = has_success && agg_sec.contains("needs.lane.result")
                && agg_sec.contains("needs.plan_lint.result");
            if !(forwards_results || legacy_gates_results) {
                errs.push(format!(
                    "ci_wf_aggregate_needs_result ({label}): aggregate job must require or forward both upstream job results"
                ));
            }
        }
    }
    // Verify cargo-deny download -> SHA-256 verification -> --locked check (including advisories) in strict order.
    let pos_dl = clean.find("EmbarkStudios/cargo-deny/releases/download/");
    let pos_sha = pos_dl.and_then(|d| {
        clean[d..].find("sha256sum").or_else(|| clean[d..].find("shasum -a 256")).map(|o| d + o)
    });
    let cd_cmd = "cargo-deny --locked --config deny.toml check advisories licenses bans sources";
    let pos_chk = pos_sha.and_then(|s| clean[s..].find(cd_cmd).map(|o| s + o));
    if pos_dl.is_none() || pos_sha.is_none() || pos_chk.is_none() {
        errs.push(format!(
            "ci_wf_cargo_deny_pipeline ({label}): workflow must download cargo-deny, verify SHA-256, and run `{cd_cmd}` in order"
        ));
    }
    // Live metadata required for check-layers and check-scope; fixture fallback forbidden in live CI.
    if !clean.contains("check-layers --live") || !clean.contains("check-scope --live") {
        errs.push(format!("ci_wf_live_layers_scope ({label}): CI must run check-layers --live and check-scope --live"));
    }
    if clean.contains("data/fixtures/bd-003") || clean.contains("--fixture-root") {
        errs.push(format!("ci_wf_fixture_in_live_ci ({label}): static fixtures may never supply live_ci check-layers/check-scope PASS"));
    }
    for (id, target, mode, sha) in EXPECTED_LANES {
        if !clean.contains(&format!("lane_id: {id}")) || !clean.contains(&format!("target: {target}"))
            || !clean.contains(&format!("mode: {mode}")) || !clean.contains(sha)
        {
            errs.push(format!("ci_wf_missing_lane ({label}): missing lane `{id}` ({target}/{mode}) or sha256"));
        }
    }
    for chk in &lanes.required_checks {
        if !clean.contains(chk.as_str()) {
            errs.push(format!("ci_wf_missing_check ({label}): workflow does not invoke `{chk}`"));
        }
    }
    match (clean.find("check-roster"), clean.find("--check-runner"), clean.find("check-scaffold"), clean.find("cargo test")) {
        (Some(r), Some(rn), Some(s), Some(t)) if r < s && rn < s && s < t => {}
        _ => errs.push(format!("ci_wf_roster_order ({label}): roster gate must precede check-scaffold and cargo test")),
    }
    // Join backslash line continuations so multi-line cargo build/test commands cannot evade covered-crate detection.
    let mut joined = String::new();
    let mut start_line = 1usize;
    for (idx, line) in clean.lines().enumerate() {
        let t = line.trim();
        if joined.is_empty() {
            start_line = idx + 1;
        }
        if let Some(prefix) = t.strip_suffix('\\') {
            joined.push_str(prefix);
            joined.push(' ');
            continue;
        }
        joined.push_str(t);
        if (joined.contains("cargo build") || joined.contains("cargo test"))
            && COVERED_PREFIXES.iter().any(|c| joined.contains(c))
        {
            errs.push(format!("ci_wf_covered_build ({label}:{start_line}): covered crate build forbidden in M0"));
        }
        joined.clear();
    }
    errs
}

fn workflow_properties<'a>(lines: &[(usize, &'a str)], indent: usize) -> impl Iterator<Item = &'a str> {
    lines.iter().filter(move |(depth, _)| *depth == indent).map(|(_, line)| *line)
}

fn unsupported_workflow_form(property: &str) -> Option<&'static str> {
    let property = workflow_node_value(property);
    if property == "?" || property.strip_prefix('?').is_some_and(|s| s.starts_with(char::is_whitespace)) {
        return Some("explicit key");
    }
    if property.strip_prefix('"').is_some_and(|s| s.split('"').next().is_some_and(|key| key.contains('\\'))) {
        return Some("escaped double-quoted key");
    }
    if property.starts_with(['{', '[']) {
        return Some("flow mapping or sequence");
    }
    let (key, value) = property.split_once(':')?;
    let value = workflow_node_value(value.trim_start());
    let close = match value.as_bytes().first()? {
        b'{' => '}',
        b'[' => ']',
        _ => return None,
    };
    // Permit visibly complete, flat inline values such as `needs: [lane, plan_lint]`.
    // Refuse nested or ambiguous flow values without interpreting their contents.
    let simple_inline = value[1..].strip_suffix(close).is_some_and(|body| {
        !body.contains(['{', '}', '[', ']'])
            && body.split(',').all(|item| !trim_yaml_scalar(item).contains(['"', '\'', '\\']))
    });
    (trim_yaml_scalar(key) == "steps" || !simple_inline).then_some("flow mapping or sequence")
}

fn reject_unsupported_workflow_forms(block: &str, start_line: usize, label: &str, errors: &mut Vec<String>) {
    let mut scalar_indent = None;
    for (offset, line) in block.lines().enumerate().skip(1) {
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        if trimmed.is_empty() || scalar_indent.is_some_and(|depth| indent > depth) {
            continue;
        }
        let property = trimmed.strip_prefix('-')
            .filter(|rest| rest.starts_with(char::is_whitespace))
            .map_or(trimmed, str::trim_start);
        if let Some(form) = unsupported_workflow_form(property) {
            errors.push(format!("ci_wf_unsupported_yaml_form ({label}:{}): {form}", start_line + offset));
        }
        // Block scalars hold text, including shell syntax that resembles YAML.
        scalar_indent = property.split_once(':').and_then(|(_, value)| {
            let value = value.trim_start();
            (value.starts_with(['|', '>'])
                && value[1..].bytes().all(|byte| matches!(byte, b'+' | b'-' | b'1'..=b'9')))
            .then_some(line.len() - property.len())
        });
    }
}

fn require_workflow_gate<'a>(
    properties: impl Iterator<Item = &'a str>,
    label: &str,
    gate: &str,
    errors: &mut Vec<String>,
) {
    for property in properties {
        let Some((key, value)) = property.split_once(':') else { continue };
        let scalar = trim_yaml_scalar(value).trim();
        let condition = scalar.strip_prefix("${{").and_then(|v| v.strip_suffix("}}")).unwrap_or(scalar).trim();
        let allowed_condition = matches!(condition, "true" | "success()" | "always()")
            || (gate == "validate_lane_receipt" && condition == VALIDATE_LANE_CONDITION)
            || (gate == "foundation_contract_tests"
                && condition == "!cancelled() && steps.roster_gate.outcome == 'success'");
        match trim_yaml_scalar(key) {
            // Required gates permit only the known success conditions used by this workflow.
            "if" if !allowed_condition => {
                errors.push(format!("ci_wf_disabled_gate ({label}): {gate} has unsupported if: {value}"));
            }
            "continue-on-error" if condition != "false" => {
                errors.push(format!("ci_wf_ignored_gate_failure ({label}): {gate} must propagate failures"));
            }
            _ => {}
        }
    }
}

fn required_workflow_steps(
    raw: &str,
    clean: &str,
    job: &str,
    step_ids: &[&str],
    label: &str,
    errors: &mut Vec<String>,
) -> BTreeMap<String, Vec<String>> {
    let (start, end) = match parse_workflow_job(clean, job) {
        Some(WorkflowJob::Block { start, end, .. }) => (start, end),
        Some(WorkflowJob::Flow { line }) => {
            errors.push(format!("ci_wf_unsupported_yaml_form ({label}:{line}): flow mapping or sequence"));
            return BTreeMap::new();
        }
        None => {
            errors.push(format!("ci_wf_missing_gate ({label}): required job {job}"));
            return BTreeMap::new();
        }
    };
    let block = &clean[start..end];
    let start_line = clean[..start].lines().count() + 1;
    reject_unsupported_workflow_forms(block, start_line, label, errors);
    let (source_lines, lines): (Vec<_>, Vec<_>) = block.lines().enumerate().skip(1)
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(offset, line)| (start_line + offset, (line.len() - line.trim_start().len(), line.trim())))
        .unzip();
    let Some(&(job_property_indent, _)) = lines.first() else { return BTreeMap::new() };
    require_workflow_gate(workflow_properties(&lines, job_property_indent), label, job, errors);
    let mut found = BTreeMap::new();
    let mut order = Vec::new();
    if let Some(index) = lines.iter().position(|&(indent, line)| indent == job_property_indent && line == "steps:")
        && let Some(&(step_indent, _)) = lines.get(index + 1)
    {
        let mut rest = &lines[index + 1..];
        while let Some(&(_, head)) = rest.first().filter(|(indent, _)| *indent == step_indent)
            && let Some(first_property) = head.strip_prefix("- ")
        {
            let end = rest[1..].iter().position(|&(indent, _)| indent <= step_indent)
                .map_or(rest.len(), |n| n + 1);
            let step = &rest[1..end];
            let properties = || std::iter::once(first_property).chain(workflow_properties(step, step_indent + 2));
            if let Some(id) = properties().find_map(|p| p.strip_prefix("id:").map(trim_yaml_scalar))
                && let Some(index) = step_ids.iter().position(|step_id| *step_id == id)
            {
                order.push(index);
                require_workflow_gate(properties(), label, id, errors);
                if matches!(id, "lane_receipt" | "upload_lane_receipt" | "verify_aggregate" | "upload_aggregate")
                    && !properties().any(|property| property == "if: always()")
                {
                    errors.push(format!("ci_wf_failure_receipt ({label}): {job}.{id} must run after failures"));
                }
                if id == "validate_lane_receipt"
                    && !properties().any(|p| p.strip_prefix("if: ").map(str::trim) == Some(VALIDATE_LANE_CONDITION))
                {
                    errors.push(format!("ci_wf_failure_receipt ({label}): {job}.{id} must validate every emitted receipt"));
                }
                if matches!(id, "foundation_contract_tests" | "workspace_checks" | "xtask_tests" | "validate_lane_receipt" | "verify_aggregate")
                    && !properties().any(|property| property == "shell: bash")
                {
                    errors.push(format!("ci_wf_check_execution ({label}): {job}.{id} must execute its Bash script"));
                }
                if id == "upload_aggregate" {
                    let with = step.iter()
                        .skip_while(|&&(indent, line)| indent != step_indent + 2 || line != "with:")
                        .skip(1)
                        .take_while(|&&(indent, _)| indent > step_indent + 2);
                    let inputs = with.filter(|&&(indent, _)| indent == step_indent + 4)
                        .map(|&(_, line)| line).collect::<Vec<_>>();
                    if !properties().any(|p| p == "uses: actions/upload-artifact@v4")
                        || inputs != ["name: ci-aggregate-receipt", "path: ci-receipts/aggregate.json", "if-no-files-found: error"]
                    {
                        errors.push(format!("ci_wf_aggregate_artifact ({label}): aggregate receipt upload must fail on missing output"));
                    }
                }
                let mut commands = Vec::new();
                if let Some(run) = step.iter().position(|&(indent, line)| indent == step_indent + 2 && line == "run: |") {
                    if matches!(id, "workspace_checks" | "formats_tests") {
                        // A YAML-looking comment inside the quoted Bash argument
                        // can change shell parsing, so check this body as written.
                        let header = source_lines[lines.len() - rest.len() + 1 + run];
                        commands.extend(raw.lines().skip(header)
                            .take_while(|line| line.trim().is_empty() || line.len() - line.trim_start().len() > step_indent + 2)
                            .filter(|line| !line.trim().is_empty())
                            .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" ")));
                    } else {
                        commands.extend(step[run + 1..].iter().take_while(|(indent, _)| *indent > step_indent + 2)
                            .map(|(_, line)| line.split_whitespace().collect::<Vec<_>>().join(" ")));
                    }
                }
                found.insert(id.to_owned(), commands);
            }
            rest = &rest[end..];
        }
    }
    if order.windows(2).any(|pair| pair[0] >= pair[1]) {
        errors.push(format!("ci_wf_gate_order ({label}): required steps in {job} are reordered or repeated"));
    }
    for id in step_ids {
        if !found.contains_key(*id) {
            errors.push(format!("ci_wf_missing_gate ({label}): required step {job}.{id}"));
        }
    }
    found
}

fn workspace_gate_body(name: &str) -> Vec<String> {
    match name {
        "check-deps" => [
            "run_chk check-deps bash -euo pipefail -c '",
            "profile_rc=0",
            r#""${XTASK_BIN}" check-deps --live-profiles --require-m0-pair --json | tee "${PROFILE_REPORT_DIR}/check-deps.json" || profile_rc=$?"#,
            r#""${XTASK_BIN}" check-deps --require-m0-pair --json"#,
            "cargo-deny --locked --config deny.toml check advisories licenses bans sources",
            r#"exit "${profile_rc}""#,
            "'",
        ].map(str::to_owned).into(),
        "check-layers" | "check-scope" | "check-stack-lock" => {
            let mode = if name == "check-stack-lock" { "--verify --live" } else { "--live" };
            vec![
                format!("run_chk {name} bash -euo pipefail -c '"),
                format!(r#""${{XTASK_BIN}}" {name} {mode} --json | tee "${{PROFILE_REPORT_DIR}}/{name}.json""#),
                "'".into(),
            ]
        }
        _ => {
            let opts = match name {
                "check-ci" => " --verify-all",
                "check-flags" => " --live",
                "check-security" => " --scaffold-receipt --root .",
                _ => "",
            };
            vec![format!(r#"run_chk {name} "${{XTASK_BIN}}" {name}{opts} --json"#)]
        }
    }
}

fn validate_workspace_checks(checks: &[String], lanes: &LanesConfig, label: &str, errors: &mut Vec<String>) {
    let preamble = [
        "set -uo pipefail", "rc=0", r#"export PROFILE_REPORT_DIR="ci-receipts/${{ matrix.lane_id }}-profile-gates""#,
        r#"mkdir -p "${PROFILE_REPORT_DIR}" || exit 1"#,
        "run_chk() {", r#"local name="$1""#, "shift", r#"echo "=== ${name} ===""#,
        r#"if "$@"; then"#, r#"echo "${name}=PASS" >> ci-receipts/checks.kv"#,
        "else", r#"echo "${name}=FAIL" >> ci-receipts/checks.kv"#, "rc=1", "fi", "}",
    ];
    let lines: Vec<_> = checks.iter().map(String::as_str).collect();
    let Some(mut gates) = lines.strip_prefix(&preamble).and_then(|lines| lines.strip_suffix(&[r#"exit "${rc}""#])) else {
        errors.push(format!("ci_wf_check_exit ({label}): workspace checks must record actual command outcomes"));
        return;
    };
    let mut required: BTreeMap<_, _> = lanes.required_checks.iter().map(String::as_str).chain(["check-security"])
        .filter(|name| !matches!(*name, "check-roster" | "check-scaffold"))
        .map(|name| (name, workspace_gate_body(name))).collect();

    // Consume complete gate statements after the preamble. An unrecognized
    // statement may change shell control flow, so later lines cannot count as gates.
    while let Some(line) = gates.first() {
        if line.starts_with('#') {
            gates = &gates[1..];
            continue;
        }
        let name = line.split_whitespace().nth(1).unwrap_or("");
        let Some(command) = required.get(name).filter(|command| {
            gates.get(..command.len()).is_some_and(|body| body.iter().copied().eq(command.iter().map(String::as_str)))
        }) else {
            errors.push(format!("ci_wf_check_execution ({label}): unexpected shell statement in workspace_checks"));
            break;
        };
        gates = &gates[command.len()..];
        required.remove(name);
    }
    for name in required.keys() {
        errors.push(format!("ci_wf_check_execution ({label}): missing executable {name} gate"));
    }
}

pub(crate) fn validate_live_workflow(raw: &str, lanes: &LanesConfig, label: &str) -> Vec<String> {
    let mut errs = validate_workflow_yaml(raw, lanes, label);
    let clean = strip_yaml_comments(raw);
    let lane = required_workflow_steps(raw, &clean, "lane", &[
        "roster_gate", "scaffold_check", "foundation_contract_tests", "workspace_checks",
        "clippy_check", "fuzz_check", "core_tests", "formats_tests", "xtask_tests", "lane_receipt",
        "validate_lane_receipt", "upload_lane_receipt",
    ], label, &mut errs);
    required_workflow_steps(raw, &clean, "plan_lint", &[], label, &mut errs);
    let aggregate = required_workflow_steps(raw, &clean, "aggregate", &["verify_aggregate", "upload_aggregate"], label, &mut errs);
    let step_lines = |id: &str| lane.get(id).map_or(&[][..], Vec::as_slice);
    for (step, body) in [
        ("foundation_contract_tests", &["set -euo pipefail", FOUNDATION_TEST_COMMAND][..]),
        ("xtask_tests", &[
            "set -euo pipefail", r#"test "${BD004_REQUIRE_CARGO_DENY}" = "1""#,
            "command -v cargo-deny >/dev/null 2>&1", XTASK_TEST_COMMAND,
        ]),
        ("formats_tests", &[
            "set -euo pipefail",
            r#"export FPLINE_LANE_RECEIPT_OUT="${GITHUB_WORKSPACE}/ci-receipts/${{ matrix.lane_id }}-formats/receipt.json""#,
            r#"export FPLINE_TESTLOG_OUT="${FPLINE_LANE_RECEIPT_OUT%/*}/testlog.ndjson""#,
            FORMATS_PROBE_COMMAND,
            r#"test -s "${FPLINE_LANE_RECEIPT_OUT}""#,
            r#"test -s "${FPLINE_TESTLOG_OUT}""#,
            r#"test -s "${FPLINE_LANE_RECEIPT_OUT%/*}/testlog-summary.json""#,
        ]),
        ("validate_lane_receipt", &["set -euo pipefail", VALIDATE_LANE_COMMAND]),
    ] {
        if step_lines(step) != body {
            errs.push(format!("ci_wf_check_execution ({label}): missing executable {step} gate"));
        }
    }
    for (step, command) in [
        ("clippy_check", WORKSPACE_CLIPPY_COMMAND),
        ("fuzz_check", CODEC_FUZZ_CHECK_COMMAND),
    ] {
        if !step_lines(step).iter().any(|line| line == command) {
            errs.push(format!("ci_wf_check_execution ({label}): missing executable {step} gate"));
        }
    }
    validate_workspace_checks(step_lines("workspace_checks"), lanes, label, &mut errs);
    let aggregate_body = [
        "set -euo pipefail", "mkdir -p ci-receipts",
        "cargo run --locked -p xtask -- check-ci \\", "--aggregate-receipts ci-receipts \\",
        "--require-live \\", r#"--candidate-rev "${GITHUB_SHA}" \"#,
        LANE_RESULT_ARG, PLAN_LINT_RESULT_ARG, "--lanes docs/delivery/lanes.toml \\",
        "--out ci-receipts/aggregate.json \\", "--json", "test -s ci-receipts/aggregate.json",
    ];
    if !aggregate.get("verify_aggregate").is_some_and(|commands| commands.as_slice() == aggregate_body) {
        errs.push(format!("ci_wf_live_aggregate ({label}): CI must require live lane receipts"));
    }
    for (name, id) in [("check-roster", "roster_gate"), ("check-scaffold", "scaffold_check")] {
        let step = step_lines(id);
        let command = format!(r#""${{XTASK_BIN}}" {name} "#);
        let receipt = format!(r#"echo "{name}=PASS" >> ci-receipts/checks.kv"#);
        let observed = (name != "check-roster" || step.iter().any(|l| l == r#""${XTASK_BIN}" check-ci --check-runner \"#))
            && matches!(
                (step.iter().position(|l| l == "set -euo pipefail"),
                 step.iter().position(|l| l.starts_with(&command) && l.ends_with(" --json")),
                 step.iter().position(|l| l == &receipt)),
                (Some(a), Some(b), Some(c)) if a < b && b < c
            );
        if !observed {
            errs.push(format!("ci_wf_check_execution ({label}): missing executable {name} gate"));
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
    let has_citation = |path: &str, origin: &str| {
        visible_markdown_lines(text).any(|line| line.contains(path) && line.contains(origin))
    };

    if adr_id.starts_with("ADR-LEAD-0") && adr_id != "ADR-LEAD-08"
        && !has_citation("planning/draft/ASSEMBLY_NOTES.md", "Lead decisions on REGISTRIES.md open points")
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
            if norm.contains("truncation")
                && !sentences.iter().any(|s| s.contains("truncation") && (s.contains("share no") || s.contains("no philox key")))
            {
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
            let mut assigns_exit7 = false;
            let mut in_decision = false;
            for line in visible_markdown_lines(text) {
                if line.starts_with("## ") {
                    in_decision = line == "## Decision";
                    continue;
                }
                for sentence in norm_text(line).split(['.', ';', ',']) {
                    let words = sentence.split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
                        .filter(|word| !word.is_empty()).collect::<Vec<_>>();
                    if !in_decision && !words.iter().any(|word| matches!(*word, "6xx" | "gym" | "gym-class")) {
                        continue;
                    }
                    for (i, _) in words.iter().enumerate().filter(|(_, word)| matches!(**word, "exit" | "exits")) {
                        if words[..i].iter().any(|word| matches!(*word, "no" | "not" | "never")) {
                            continue;
                        }
                        let code = words[i + 1..].iter().copied()
                            .find(|word| !matches!(*word, "with" | "process" | "exit" | "code"));
                        match code {
                            Some("7") if in_decision && words.contains(&"6xx") => assigns_exit7 = true,
                            Some(code) if code.parse::<i64>().is_ok() && code != "7" => {
                                errs.push(format!("adr_lead_04_wrong_exit_code ({adr_id}): 6xx refusals must exit 7; found {code}"));
                                break;
                            }
                            _ => {}
                        }
                    }
                }
            }
            if !assigns_exit7 {
                errs.push(format!("adr_lead_04_missing_exit7 ({adr_id}): decision must assign 6xx refusals to exit code 7"));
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
                    errs.push(format!("adr_lead_05_non_305_refusal_code ({adr_id}): non-305 refusal code `{digits}` forbidden"));
                }
                rest = after;
            }
            if !sentences.iter().any(|s| s.contains("dedicated") && (s.contains("no ") || s.contains("not ")))
                || sentences.iter().any(|s| s.contains("dedicated") && s.contains("allocat") && !s.contains("no ") && !s.contains("not "))
            {
                errs.push(format!("adr_lead_05_missing_no_dedicated_clause ({adr_id}): must prohibit allocating a dedicated gym-only code"));
            }
        }
        "ADR-LEAD-08"
            if !has_citation("planning/review/R9_LEAD_DECISIONS.md", "L9-03") =>
        {
            errs.push(format!("adr_provenance_missing ({adr_id}): must cite planning/review/R9_LEAD_DECISIONS.md L9-03"));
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
                let an_p = root.join("planning/draft/ASSEMBLY_NOTES.md");
                match fs::read_to_string(&an_p) {
                    Ok(an) => {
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
                    Err(e) => errs.push(format!("golden_rulings_source_read ({}): {e}", an_p.display())),
                }
                let r9_p = root.join("planning/review/R9_LEAD_DECISIONS.md");
                match fs::read_to_string(&r9_p) {
                    Ok(r9) => {
                        let p = "L9-03 · ADR-LEAD-08 is allocated (group G, BDF9-42).";
                        if !r9.contains(p) || !rulings.contains(p) {
                            errs.push("golden_rulings_drift: L9-03 verbatim phrase missing".into());
                        }
                    }
                    Err(e) => errs.push(format!("golden_rulings_source_read ({}): {e}", r9_p.display())),
                }
            }
        }
        Err(e) => errs.push(format!("golden_rulings_read ({}): {e}", rulings_path.display())),
    }
    errs
}

pub(crate) fn detect_covered_packages(
    workspace_root: &Path,
    metadata_override: Option<&Path>,
) -> Result<Vec<String>, String> {
    let raw = if let Some(mp) = metadata_override {
        fs::read_to_string(mp).map_err(|e| format!("ci_metadata_read ({}): {e}", mp.display()))?
    } else {
        let manifest = workspace_root.join("Cargo.toml");
        let out = timed_output(
            // Profile-specific covered packages can be dormant in default metadata.
            Command::new("cargo").args(["metadata", "--all-features", "--format-version", "1", "--manifest-path"]).arg(&manifest),
            CARGO_METADATA_ONLINE_TIMEOUT,
            ProcessIo::Capture,
        )
        .map_err(|e| format!("ci_metadata_spawn ({}): {e}", manifest.display()))?;
        if !out.status.success() {
            return Err(format!(
                "ci_metadata_failed ({}): {}",
                manifest.display(),
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        String::from_utf8(out.stdout).map_err(|e| format!("ci_metadata_utf8: {e}"))?
    };
    let meta = parse_cargo_metadata_json(&raw, None).map_err(|e| format!("ci_metadata_parse: {e}"))?;
    if meta.resolve_nodes.is_empty() {
        return Err("ci_metadata_no_resolve: cargo metadata missing resolved dependency graph".into());
    }
    let mut found = BTreeSet::new();
    for node_id in meta.resolve_nodes.keys() {
        if let Some(pkg) = meta.packages.get(node_id) && is_covered_package_name(&pkg.name) {
            found.insert(pkg.name.clone());
        }
    }
    for pkg in meta.packages.values() {
        if is_covered_package_name(&pkg.name) {
            found.insert(pkg.name.clone());
        }
    }
    Ok(found.into_iter().collect())
}

pub(crate) fn evaluate_lane_runner(
    roster_raw: &str,
    roster_label: &str,
    workspace_root: Option<&Path>,
    metadata_override: Option<&Path>,
    runner: (&str, &str),
    declared_covered: Option<bool>,
    require_listed: bool,
) -> RunnerGateResult {
    let (operator, model_family) = runner;
    let roster_digest = blake3::prefixed_digest(roster_raw.as_bytes());
    let cov = match workspace_root {
        Some(ws) => match detect_covered_packages(ws, metadata_override) {
            Ok(v) => v,
            Err(e) => {
                return RunnerGateResult {
                    admitted: false,
                    mode: "metadata_error".into(),
                    derived_covered: true,
                    roster_digest,
                    covered_crates_found: Vec::new(),
                    diagnostic: Some(e),
                };
            }
        },
        None => Vec::new(),
    };
    let derived_covered = !cov.is_empty();
    let fail = |mode: &str, msg: String| RunnerGateResult {
        admitted: false,
        mode: mode.into(),
        derived_covered,
        roster_digest: roster_digest.clone(),
        covered_crates_found: cov.clone(),
        diagnostic: Some(msg),
    };
    let roster = match parse_roster_str(roster_raw, roster_label) {
        Ok(r) => r,
        Err(e) => return fail("roster_invalid", e),
    };
    let eval = evaluate_roster(&roster);
    if !eval.admitted {
        return fail("roster_rejected", eval.diagnostics.join("; "));
    }
    if declared_covered == Some(false) && derived_covered {
        return fail(
            "covered_crates_unclaimed",
            format!("ci_covered_crate_without_covered_gate: declared uncovered but cargo metadata resolved covered packages {cov:?}"),
        );
    }
    let effective_covered = derived_covered || declared_covered.unwrap_or(false);
    let matched: Vec<_> = roster.runners.iter()
        .filter(|r| r.operator == operator && r.model_family == model_family)
        .collect();
    if effective_covered || require_listed {
        if matched.is_empty() {
            return fail(
                "absent_from_roster",
                format!("ci_runner_absent_from_roster: runner ({operator}, {model_family}) absent from {roster_label}; stopped before compiling covered code"),
            );
        }
        if effective_covered {
            let ok = matched.iter().any(|r| r.covered && matches!(eval.verdicts.get(&r.runner_id), Some(RunnerVerdict::AdmittedCovered { .. })));
            if !ok {
                return fail(
                    "not_admitted_covered",
                    format!("ci_runner_not_admitted_covered: runner ({operator}, {model_family}) lacks OPEN-001 (b) covered admission"),
                );
            }
            return RunnerGateResult { admitted: true, mode: "admitted_covered".into(), derived_covered, roster_digest, covered_crates_found: cov, diagnostic: None };
        }
    }
    let mode = if matched.is_empty() { "uncovered_m0_no_covered_code" } else { "admitted_uncovered" };
    RunnerGateResult { admitted: true, mode: mode.into(), derived_covered, roster_digest, covered_crates_found: cov, diagnostic: None }
}

fn validate_live_identity(revision: &str, head: &str, toolchain: &str, target: &str) -> Result<(), String> {
    if revision.len() != 40 || !revision.bytes().all(|b| b.is_ascii_hexdigit()) || revision != head {
        return Err("ci_live_revision: candidate revision does not match the observed checkout".into());
    }
    if toolchain.split_whitespace().next() != Some(&format!("{EXPECTED_TOOLCHAIN}-{target}")[..]) {
        return Err("ci_live_toolchain: active toolchain does not match the pinned lane".into());
    }
    Ok(())
}

fn require_ci_roster_scope(raw: &str, label: &str, operator: &str, model: &str) -> Result<(), String> {
    let roster = parse_roster_str(raw, label)?;
    let evaluation = evaluate_roster(&roster);
    if evaluation.admitted && roster.runners.iter().any(|runner| {
        runner.operator == operator && runner.model_family == model && runner.covered
            && runner.assigned_scope.iter().any(|scope| scope == "ci")
            && matches!(evaluation.verdicts.get(&runner.runner_id), Some(RunnerVerdict::AdmittedCovered { .. }))
    }) {
        Ok(())
    } else {
        Err(format!("ci_runner_missing_ci_scope: runner ({operator}, {model}) has no covered CI admission"))
    }
}

fn current_revision(root: &Path) -> Result<String, String> {
    let out = timed_output(
        Command::new("git").args(["rev-parse", "--verify", "HEAD"]).current_dir(root),
        CARGO_METADATA_ONLINE_TIMEOUT, ProcessIo::Capture,
    ).map_err(|err| format!("ci_live_identity: git: {err}"))?;
    if !out.status.success() {
        return Err(format!("ci_live_identity: git exited {}", out.status));
    }
    String::from_utf8(out.stdout).map(|value| value.trim().to_owned())
        .map_err(|err| format!("ci_live_identity: git: {err}"))
}

fn require_clean_checkout(root: &Path) -> Result<(), String> {
    for scope in [&[][..], &["--ignored", "--", ".cargo"][..]] {
        let out = timed_output(
            Command::new("git").args(["status", "--porcelain", "--untracked-files=all", "--ignore-submodules=none"])
                .args(scope).current_dir(root),
            CARGO_METADATA_ONLINE_TIMEOUT, ProcessIo::Capture,
        ).map_err(|err| format!("ci_live_checkout: git status: {err}"))?;
        if !out.status.success() {
            return Err(format!("ci_live_checkout: git status exited {}", out.status));
        }
        if !out.stdout.is_empty() {
            return Err("ci_live_checkout: checkout contains modified or untracked build inputs".into());
        }
    }
    Ok(())
}

fn observe_live_identity(root: &Path, revision: &str, target: &str) -> Result<(), String> {
    let observe = |bin: &str, args: &[&str]| {
        let out = timed_output(
            Command::new(bin).args(args).current_dir(root),
            CARGO_METADATA_ONLINE_TIMEOUT,
            ProcessIo::Capture,
        ).map_err(|err| format!("ci_live_identity: {bin}: {err}"))?;
        if !out.status.success() {
            return Err(format!("ci_live_identity: {bin} exited {}", out.status));
        }
        String::from_utf8(out.stdout).map_err(|err| format!("ci_live_identity: {bin}: {err}"))
    };
    let head = current_revision(root)?;
    let toolchain = observe("rustup", &["show", "active-toolchain"])?;
    validate_live_identity(revision, &head, &toolchain, target)?;
    require_clean_checkout(root)
}

pub(crate) fn compute_determinism_digests(
    rev: &str,
    plan_rev: &str,
    lock_dig: &str,
    resolved_profiles: &[String],
    lanes_dig: &str,
    rulings_dig: &str,
    ka_sub_12_output_digest: &str,
) -> Result<(String, String), String> {
    if !is_valid_blake3_digest(ka_sub_12_output_digest) {
        return Err(format!(
            "ci_ka_sub_12_digest_invalid: expected blake3:<64 hex> KA-SUB-12 output digest, got `{ka_sub_12_output_digest}`"
        ));
    }
    let exact = compute_exact_digest(rev, plan_rev, lock_dig, resolved_profiles, lanes_dig, rulings_dig);
    let bp = bitwise_digest(&exact, ka_sub_12_output_digest);
    Ok((exact, bp))
}

fn bitwise_digest(exact: &str, ka_sub_12_output_digest: &str) -> String {
    blake3::prefixed_digest(format!(
        "fpline.ci.bitwise_portable/2\nexact={exact}\nka_sub_12_output={ka_sub_12_output_digest}\n",
    ).as_bytes())
}

fn compute_exact_digest(
    rev: &str, plan_rev: &str, lock_dig: &str, resolved_profiles: &[String],
    lanes_dig: &str, rulings_dig: &str,
) -> String {
    let mut profiles = resolved_profiles.to_vec();
    profiles.sort();
    blake3::prefixed_digest(format!(
        "fpline.ci.exact/1\nrev={rev}\nplan={plan_rev}\nlock={lock_dig}\ntoolchain={EXPECTED_TOOLCHAIN}\nprofiles={}\nlanes={lanes_dig}\nrulings={rulings_dig}\n",
        profiles.join(",")
    ).as_bytes())
}

fn read_ci_digest(path: &Path, code: &str) -> Result<String, String> {
    fs::read(path).map(|bytes| blake3::prefixed_digest(&bytes))
        .map_err(|error| format!("{code} ({}): {error}", path.display()))
}

pub(crate) fn parse_checks_kv(raw: &str, label: &str) -> Result<BTreeMap<String, String>, Vec<String>> {
    let mut checks = BTreeMap::new();
    let mut errs = Vec::new();
    for (idx, line) in raw.lines().enumerate() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let Some((k, v)) = t.split_once('=') else {
            errs.push(format!("ci_checks_file_malformed ({label}:{}): expected key=PASS|FAIL, got `{t}`", idx + 1));
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        if k.is_empty() {
            errs.push(format!("ci_checks_file_malformed ({label}:{}): empty check name", idx + 1));
            continue;
        }
        if matches!(v, "PASS" | "FAIL") {
            if checks.insert(k.to_owned(), v.to_owned()).is_some() {
                errs.push(format!("ci_checks_duplicate ({label}:{}): repeated check `{k}`", idx + 1));
            }
        } else {
            errs.push(format!("ci_checks_invalid_value ({label}:{}): check `{k}` has invalid status `{v}`; only PASS or FAIL allowed", idx + 1));
        }
    }
    if errs.is_empty() { Ok(checks) } else { Err(errs) }
}

pub(crate) fn render_lane_receipt_json(r: &LaneReceipt) -> String {
    let checks: Vec<String> = r.checks.iter().map(|(k, v)| format!("{}:{}", jstr(k), jstr(v))).collect();
    let provenance = results_provenance(&r.evidence_class);
    let layers_frag = r.check_layers_receipt_digest.as_ref()
        .map_or_else(String::new, |digest| format!(",\"check_layers_receipt_digest\":{}", jstr(digest)));
    let resolved_frag = match &r.resolved_profiles {
        Some(rp) => format!(",\"resolved_profiles\":{}", str_array(rp)),
        _ => String::new(),
    };
    let profile_frag = r.profile_receipts.as_ref().map_or_else(String::new, |evidence| {
        format!(",\"profile_receipts\":{}", evidence.to_json().to_canonical_json())
    });
    let mut dsr_frag = r.dsr_config_digest.as_ref().map_or_else(String::new, |digest| {
        format!(",\"dsr_config_digest\":{}", jstr(digest))
    });
    if let Some(digest) = &r.core_summary_digest {
        dsr_frag.push_str(",\"core_summary_digest\":");
        dsr_frag.push_str(&jstr(digest));
    }
    if let Some(digest) = &r.formats_summary_digest {
        dsr_frag.push_str(",\"formats_summary_digest\":");
        dsr_frag.push_str(&jstr(digest));
    }
    let provenance = if r.dsr_config_digest.is_some() { "dsr_reported" } else { provenance };
    format!(
        "{{\"schema\":\"fpline.ci_lane_receipt/1\",\"receipt_kind\":\"lane\",\"evidence_class\":{},\"lane_id\":{},\"target\":{},\"mode\":{},\"toolchain\":{},\"candidate_rev\":{},\"plan_rev\":{},\"stack_lock_digest\":{},\"declared_profiles\":{}{resolved_frag},\"runner_operator\":{},\"runner_model_family\":{},\"covered_build\":{},\"roster_admitted\":{},\"roster_digest\":{},\"results_provenance\":\"{provenance}\",\"checks\":{{{}}}{layers_frag}{profile_frag}{dsr_frag},\"exact_digest\":{},\"bitwise_portable_digest\":{},\"formats_output_digest\":{},\"verdict\":{},\"diagnostic\":{}}}",
        jstr(&r.evidence_class), jstr(&r.lane_id), jstr(&r.target), jstr(&r.mode), jstr(&r.toolchain),
        jstr(&r.candidate_rev), jstr(&r.plan_rev), jstr(&r.stack_lock_digest),
        str_array(&r.declared_profiles),
        jstr(&r.runner_operator), jstr(&r.runner_model_family), r.covered_build, r.roster_admitted,
        jstr(&r.roster_digest), checks.join(","), opt_str(r.exact_digest.as_deref()),
        opt_str(r.bitwise_portable_digest.as_deref()), opt_str(r.formats_output_digest.as_deref()),
        jstr(&r.verdict), opt_str(r.diagnostic.as_deref()),
    )
}

fn results_provenance(evidence_class: &str) -> &'static str {
    if evidence_class == "live_ci" { "workflow_reported" } else { "synthetic" }
}

fn layers_reported_pass(evidence_class: &str, checks: &BTreeMap<String, String>) -> bool {
    evidence_class == "live_ci" && checks.get("check-layers").map(String::as_str) == Some("PASS")
}

fn layers_receipt_digest(lane_path: &Path, lane_id: &str, profiles: &[String]) -> Result<String, String> {
    if !EXPECTED_LANES.iter().any(|(id, ..)| *id == lane_id) {
        return Err(format!("ci_receipt_lane: unknown lane {lane_id:?}"));
    }
    let path = lane_path.with_file_name(format!("{lane_id}-resolved-profiles.txt"));
    let bytes = fs::read(&path).map_err(|error| format!("ci_layers_receipt_read ({}): {error}", path.display()))?;
    if bytes != format!("{}\n", profiles.join(",")).as_bytes() {
        return Err(format!("ci_layers_receipt_profiles ({}): profiles differ from lane", path.display()));
    }
    Ok(blake3::prefixed_digest(&bytes))
}

fn formats_corpus_digest(root: &Path) -> Result<String, String> {
    let registry = fs::read_to_string(root.join("registries/fuzz_targets.toml")).map_err(|e| e.to_string())?;
    let registry = parse_fuzz_registry(&registry, None)
        .map_err(|errors| errors.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))?;
    let row = registry.targets.into_iter().find(|row| row.target_id == "fpln_codec" && row.status == "implemented")
        .ok_or("missing implemented fpln_codec corpus registration")?;
    verify_target_corpus_on_disk(root, &row.target_id, &row.corpus_manifest, &row.corpus_dir, &row.corpus_digest)
        .map_err(|error| error.to_string())?;
    Ok(row.corpus_digest)
}

fn crc32c_reference(bytes: &[u8]) -> String {
    let mut crc = u32::MAX;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let carry = crc & 1;
            crc >>= 1;
            if carry != 0 {
                crc ^= 0x82f6_3b78; // Reflected Castagnoli polynomial.
            }
        }
    }
    format!("0x{:08x}", !crc)
}

fn read_formats_evidence(root: &Path, lane_path: &Path, lane: &LaneReceipt) -> Result<(String, Option<String>), String> {
    if !EXPECTED_LANES.iter().any(|(id, ..)| *id == lane.lane_id) {
        return Err(format!("ci_formats_receipt_lane: unknown lane {:?}", lane.lane_id));
    }
    let path = lane_path.with_file_name(format!("{}-formats", lane.lane_id)).join("receipt.json");
    let error = |detail: &str| format!("ci_formats_receipt ({}): {detail}", path.display());
    let raw = fs::read_to_string(&path).map_err(|e| error(&e.to_string()))?;
    let receipt = json::parse(&raw).map_err(|e| error(&e.to_string()))?;
    let machine = if lane.target == "x86_64-unknown-linux-gnu" { "x86_64-linux" } else { "aarch64-darwin" };
    for (key, expected) in [
        ("schema", "fpline.bd013_lane_receipt/2"),
        ("verdict", "PASS"),
        ("candidate_rev", lane.candidate_rev.as_str()),
        ("stack_lock_digest", lane.stack_lock_digest.as_str()),
        ("toolchain", lane.toolchain.as_str()),
        ("lane_id", lane.lane_id.as_str()),
        ("target", lane.target.as_str()),
        ("mode", lane.mode.as_str()),
        ("lane_machine", machine),
    ] {
        if receipt.get(key).and_then(Json::as_str) != Some(expected) {
            return Err(error(&format!("{key} does not match {expected}")));
        }
    }
    const ISCSI_READ10_PDU: [u8; 48] = [
        0x01, 0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x14, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x14, 0x00, 0x00,
        0x00, 0x18, 0x28, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00,
    ];
    let corpus_digest = formats_corpus_digest(root).map_err(|e| error(&e))?;
    for (key, expected) in [
        ("corpus_digest", corpus_digest),
        ("crc32c_check", crc32c_reference(b"123456789")),
        ("crc32c_iscsi_read10", crc32c_reference(&ISCSI_READ10_PDU)),
    ] {
        if receipt.get(key).and_then(Json::as_str) != Some(expected.as_str()) {
            return Err(error(&format!("{key} does not match {expected}")));
        }
    }
    let outputs = receipt.get("encoded_outputs").and_then(Json::as_object)
        .ok_or_else(|| error("missing encoded outputs"))?;
    if outputs.len() != 4 || outputs.get("schema").and_then(Json::as_str) != Some("fpline.bd013_encoded_outputs/1")
        || ["fmt_qty_1_v1", "fmt_testlog_1_v1", "kit_dispatch_v3"].iter()
            .any(|key| !outputs.get(*key).and_then(Json::as_str).is_some_and(is_valid_blake3_digest))
    {
        return Err(error("invalid encoded output digest manifest"));
    }
    let digest = blake3::prefixed_digest(Json::Object(outputs.clone()).to_canonical_json().as_bytes());
    if receipt.get("formats_output_digest").and_then(Json::as_str) != Some(digest.as_str()) {
        return Err(error("formats output digest disagrees with the encoded output manifest"));
    }
    let summary = if lane.dsr_config_digest.is_some() && lane.verdict != "FAIL" {
        Some(formats_evidence::verify(root, &path, lane, &raw, outputs).map_err(|e| error(&e))?)
    } else {
        None
    };
    Ok((digest, summary))
}

fn read_verified_lane_receipt(root: &Path, path: &Path) -> Result<(String, LaneReceipt), Vec<String>> {
    let raw = fs::read_to_string(path)
        .map_err(|error| vec![format!("ci_receipt_read ({}): {error}", path.display())])?;
    let lane = parse_lane_receipt(&raw, &path.display().to_string(), true)?;
    if let Some(expected) = &lane.dsr_config_digest {
        let config = root.join(dsr_lanes::config_path(&lane.mode));
        let actual = dsr_lanes::verify_config(&config, &lane.mode).map_err(|error| vec![error])?;
        if &actual != expected {
            return Err(vec![format!("ci_dsr_receipt_config ({}): lane config digest does not match the checkout", path.display())]);
        }
        if let Some(pin) = &lane.core_summary_digest {
            let observed = core_evidence::load(root, path, &lane).map_err(|error| vec![error])?;
            if &observed != pin {
                return Err(vec![format!("ci_core_evidence ({}): summary digest mismatch", path.display())]);
            }
        }
    }
    if let Some(expected) = &lane.profile_receipts {
        let actual = profile_receipts::load(path, &lane.lane_id, &lane.declared_profiles, &expected.profiles_digest)
            .map_err(|error| vec![error])?;
        if &actual != expected {
            return Err(vec![format!("ci_profile_receipt_digest ({}): profile-gate artifacts differ from lane receipt", path.display())]);
        }
    } else if let Some(expected) = &lane.check_layers_receipt_digest {
        let actual = layers_receipt_digest(path, &lane.lane_id, lane.resolved_profiles.as_deref().unwrap_or(&[]))
            .map_err(|error| vec![error])?;
        if &actual != expected {
            return Err(vec![format!("ci_layers_receipt_digest ({}): check-layers receipt digest mismatch", path.display())]);
        }
    }
    if lane.evidence_class == "live_ci" && let Some(expected) = &lane.formats_output_digest {
        let (output, summary) = read_formats_evidence(root, path, &lane).map_err(|error| vec![error])?;
        if output != *expected || summary != lane.formats_summary_digest {
            return Err(vec![format!("ci_formats_receipt_digest ({}): formats artifact differs from lane receipt", path.display())]);
        }
    }
    Ok((raw, lane))
}

pub(crate) fn render_aggregate_receipt_json(a: &AggregateReceipt) -> String {
    let observed = |value: &str| opt_str((!value.is_empty()).then_some(value));
    let activation = a.profiles_digest.as_ref().map_or_else(String::new, |digest| format!(
        ",\"activation_history\":\"current_workspace_snapshot_only\",\"profiles_digest\":{},\"inactive_profiles\":{}",
        jstr(digest), Json::Object(a.inactive_profiles.clone()).to_canonical_json(),
    ));
    let dsr = if a.dsr_config_digests.is_empty() { String::new() } else {
        let digests = a.dsr_config_digests.iter().map(|(lane, digest)| {
            (lane.clone(), Json::Str(digest.clone()))
        }).collect();
        format!(",\"dsr_config_digests\":{}", Json::Object(digests).to_canonical_json())
    };
    let dsr_runs = if a.dsr_run_evidence.is_empty() { String::new() } else {
        format!(",\"dsr_run_evidence\":{}", Json::Object(a.dsr_run_evidence.clone()).to_canonical_json())
    };
    format!(
        "{{\"schema\":\"fpline.ci_aggregate_receipt/1\",\"receipt_kind\":\"aggregate\",\"evidence_class\":{},\"candidate_rev\":{},\"plan_rev\":{},\"stack_lock_digest\":{},\"toolchain\":{},\"declared_profiles\":{},\"resolved_profiles\":{}{activation}{dsr}{dsr_runs},\"lanes_present\":{},\"lanes_missing\":{},\"exact_digest\":{},\"bitwise_portable_digest\":{},\"formats_output_digest\":{},\"qualified\":{},\"verdict\":{},\"diagnostics\":{}}}",
        observed(&a.evidence_class), observed(&a.candidate_rev), observed(&a.plan_rev), observed(&a.stack_lock_digest),
        observed(&a.toolchain), str_array(&a.declared_profiles), str_array(&a.resolved_profiles),
        str_array(&a.lanes_present), str_array(&a.lanes_missing),
        opt_str(a.exact_digest.as_deref()), opt_str(a.bitwise_portable_digest.as_deref()),
        opt_str(a.formats_output_digest.as_deref()),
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
    // Pinned historical synthetic fixtures predate the provenance field.
    parse_lane_receipt(raw, label, false)
}

fn parse_lane_receipt(raw: &str, label: &str, require_provenance: bool) -> Result<LaneReceipt, Vec<String>> {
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
    let dsr_config_digest = obj.get("dsr_config_digest").and_then(Json::as_str).map(str::to_owned);
    let provenance = if obj.contains_key("dsr_config_digest") {
        if evidence_class != "live_ci" || !dsr_config_digest.as_deref().is_some_and(is_valid_blake3_digest) {
            errs.push(format!("ci_dsr_receipt_config ({label}): a dsr receipt requires live_ci and a valid config digest"));
        }
        "dsr_reported"
    } else {
        results_provenance(&evidence_class)
    };
    if (require_provenance || evidence_class == "live_ci" || obj.contains_key("results_provenance"))
        && obj.get("results_provenance").and_then(Json::as_str) != Some(provenance)
    {
        errs.push(format!("ci_receipt_results_provenance ({label}): expected {provenance}"));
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
    for (k, v) in [("plan_rev", &plan_rev), ("stack_lock_digest", &stack_lock_digest), ("roster_digest", &roster_digest)] {
        if !is_valid_blake3_digest(v) { errs.push(format!("ci_receipt_digest ({label}): invalid blake3 `{k}`")); }
    }
    let declared_profiles = j_str_vec(obj, "declared_profiles", label, &mut errs);
    let resolved_profiles = j_str_vec(obj, "resolved_profiles", label, &mut errs);
    let verdict = j_req_str(obj, "verdict", label, &mut errs);
    let mut read_digest = |key| match obj.get(key) {
        Some(Json::Str(digest)) if is_valid_blake3_digest(digest) => Some(digest.clone()),
        Some(Json::Null) if verdict == "FAIL" => None,
        _ => {
            errs.push(format!("ci_receipt_digest ({label}): invalid blake3 `{key}`"));
            None
        }
    };
    let exact_digest = read_digest("exact_digest");
    let bitwise_portable_digest = read_digest("bitwise_portable_digest");
    let (core_summary_digest, formats_summary_digest) = if dsr_config_digest.is_some() && verdict != "FAIL" {
        (read_digest("core_summary_digest"), read_digest("formats_summary_digest"))
    } else {
        if obj.contains_key("core_summary_digest") {
            errs.push(format!("ci_core_evidence ({label}): unexpected core summary pin"));
        }
        if obj.contains_key("formats_summary_digest") {
            errs.push(format!("ci_formats_receipt_digest ({label}): unexpected formats summary pin"));
        }
        (None, None)
    };
    let formats_output_digest = match obj.get("formats_output_digest") {
        Some(Json::Str(digest)) if is_valid_blake3_digest(digest) => Some(digest.clone()),
        None | Some(Json::Null) if evidence_class != "live_ci" || verdict == "FAIL" => None,
        _ => {
            errs.push(format!("ci_formats_receipt_digest ({label}): missing or invalid formats_output_digest"));
            None
        }
    };
    let profile_receipts = obj.get("profile_receipts").and_then(|value| {
        match profile_receipts::Evidence::parse(value, &declared_profiles) {
            Ok(evidence) if evidence_class == "live_ci" => Some(evidence),
            Ok(_) => { errs.push(format!("ci_profile_receipt ({label}): required a live workflow")); None }
            Err(error) => { errs.push(format!("ci_profile_receipt ({label}): {error}")); None }
        }
    });
    let valid_resolution = if let Some(evidence) = &profile_receipts {
        resolved_profiles == evidence.resolved_profiles(&declared_profiles)
    } else {
        declared_profiles == resolved_profiles
            || (evidence_class == "live_ci" && verdict == "FAIL" && resolved_profiles.is_empty())
    };
    if !valid_resolution || declared_profiles.iter().collect::<BTreeSet<_>>().len() != declared_profiles.len()
        || EXPECTED_PROFILES.iter().any(|p| !declared_profiles.iter().any(|x| x == p))
    {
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
                Some(s @ ("PASS" | "FAIL" | "NOT-ACTIVE")) => { checks.insert(k.clone(), s.to_owned()); }
                _ => errs.push(format!("ci_receipt_check_val ({label}): invalid outcome for `{k}`")),
            }
        },
    }
    let check_layers_receipt_digest = obj.get("check_layers_receipt_digest").and_then(Json::as_str).map(str::to_owned);
    let uses_legacy_layers = profile_receipts.is_none()
        && layers_reported_pass(&evidence_class, &checks)
        && (verdict != "FAIL" || obj.contains_key("check_layers_receipt_digest"));
    if uses_legacy_layers {
        if !check_layers_receipt_digest.as_deref().is_some_and(is_valid_blake3_digest) {
            errs.push(format!("ci_layers_receipt_digest ({label}): live check-layers PASS requires a receipt digest"));
        }
    } else if obj.contains_key("check_layers_receipt_digest") {
        errs.push(format!("ci_layers_receipt_digest ({label}): digest requires a workflow-reported check-layers PASS"));
    }
    let has_inactive = profile_receipts.as_ref().is_some_and(|evidence| !evidence.inactive_profiles.is_empty());
    if !matches!(verdict.as_str(), "PASS" | "FAIL" | "NOT-ACTIVE")
        || (verdict != "FAIL" && (verdict == "NOT-ACTIVE") != has_inactive)
    {
        errs.push(format!("ci_receipt_verdict ({label}): verdict disagrees with profile activation"));
    }
    if verdict != "FAIL" && (!roster_admitted || checks.values().any(|v| v == "FAIL")) {
        errs.push(format!("ci_receipt_inconsistent ({label}): successful execution requires roster admission and all checks successful"));
    }
    for (name, status) in &checks {
        let profile_gate = profile_receipts::GATES.contains(&name.as_str());
        if (status == "NOT-ACTIVE" && !(has_inactive && profile_gate))
            || (has_inactive && profile_gate && status == "PASS")
        {
            errs.push(format!("ci_receipt_check_val ({label}): `{name}` disagrees with profile activation"));
        }
    }
    if evidence_class == "live_ci" && verdict != "FAIL" {
        if candidate_rev.len() != 40 || !candidate_rev.bytes().all(|b| b.is_ascii_hexdigit()) {
            errs.push(format!("ci_live_revision ({label}): a live PASS requires a full observed candidate revision"));
        }
        for name in EXPECTED_REQUIRED_CHECKS {
            let expected = if has_inactive && profile_receipts::GATES.contains(name) { "NOT-ACTIVE" } else { "PASS" };
            if checks.get(*name).map(String::as_str) != Some(expected) {
                errs.push(format!("ci_live_required_check ({label}): missing {expected} for {name}"));
            }
        }
        if dsr_config_digest.is_some() {
            if !covered_build {
                errs.push(format!("ci_dsr_receipt_roster ({label}): native M0 must declare covered execution"));
            }
            for name in dsr_lanes::REQUIRED_STEPS {
                if checks.get(*name).map(String::as_str) != Some("PASS") {
                    errs.push(format!("ci_live_required_check ({label}): missing PASS for {name}"));
                }
            }
        }
    }
    if !errs.is_empty() { return Err(errs); }
    Ok(LaneReceipt {
        evidence_class, lane_id, target, mode, toolchain, candidate_rev, plan_rev,
        stack_lock_digest, declared_profiles, resolved_profiles: Some(resolved_profiles),
        runner_operator, runner_model_family, covered_build, roster_admitted, roster_digest, dsr_config_digest, core_summary_digest, formats_summary_digest,
        checks, check_layers_receipt_digest, profile_receipts, exact_digest, bitwise_portable_digest, formats_output_digest, verdict,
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
    let profile_evidence = by_lane.values().find_map(|r| r.profile_receipts.as_ref());
    let resolved_profiles = profile_evidence.map(|evidence| evidence.resolved_profiles(&declared_profiles))
        .or_else(|| first.and_then(|r| r.resolved_profiles.clone())).unwrap_or_default();
    let inactive_profiles = profile_evidence.map(|evidence| evidence.inactive_profiles.clone()).unwrap_or_default();
    let profiles_digest = profile_evidence.map(|evidence| evidence.profiles_digest.clone());
    let baseline_exact = by_lane.values().find_map(|r| r.exact_digest.as_ref());
    let baseline_bitwise = by_lane.values().find_map(|r| r.bitwise_portable_digest.as_ref());
    let baseline_formats = by_lane.values().find_map(|r| r.formats_output_digest.as_ref());
    let mut exact_digest = baseline_exact.cloned();
    let mut bitwise_portable_digest = baseline_bitwise.cloned();

    for (id, r) in &by_lane {
        if !r.roster_admitted { diagnostics.push(format!("ci_agg_roster_refused: `{id}` not admitted")); }
        if r.verdict == "FAIL" {
            let detail = r.diagnostic.as_deref().unwrap_or("failed checks or workflow step");
            diagnostics.push(format!("ci_agg_lane_failed: `{id}` verdict FAIL: {detail}"));
        }
        if r.evidence_class == "live_ci" && r.verdict != "FAIL" && r.profile_receipts.is_none() {
            diagnostics.push(format!("ci_agg_profile_evidence_required: `{id}` missing live profile-gate artifacts"));
        }
        if r.profile_receipts.is_some() && r.profile_receipts.as_ref().map(|evidence| (&evidence.profiles_digest, &evidence.inactive_profiles))
            != profile_evidence.map(|evidence| (&evidence.profiles_digest, &evidence.inactive_profiles))
        {
            diagnostics.push(format!("ci_agg_activation_drift: `{id}` activation evidence differs"));
        }
        if r.checks.is_empty() {
            diagnostics.push(format!("ci_agg_empty_checks: `{id}` reported zero checks"));
        }
        for req in &lanes.required_checks {
            match r.checks.get(req) {
                None => diagnostics.push(format!("ci_agg_missing_required_check: `{id}` missing required check `{req}`")),
                Some(v) if v == "FAIL" => diagnostics.push(format!("ci_agg_required_check_failed: `{id}` required check `{req}` is `{v}`")),
                _ => {}
            }
        }
        if r.evidence_class != evidence_class { diagnostics.push(format!("ci_agg_evidence_class_mismatch: `{id}`")); evidence_class = "mixed".into(); }
        if r.candidate_rev != candidate_rev || r.plan_rev != plan_rev || r.stack_lock_digest != stack_lock_digest {
            diagnostics.push(format!("ci_agg_stale_lane: `{id}` rev/plan/lock differs"));
        }
        if r.toolchain != toolchain || r.declared_profiles != declared_profiles
            || ((r.verdict != "FAIL" || r.profile_receipts.is_some()) && r.resolved_profiles.as_deref() != Some(resolved_profiles.as_slice()))
        {
            diagnostics.push(format!("ci_agg_profile_drift: `{id}` toolchain/profiles differ"));
        }
        if r.exact_digest.as_ref().is_some_and(|digest| Some(digest) != baseline_exact) {
            diagnostics.push(format!("ci_agg_exact_mismatch: `{id}`"));
            exact_digest = None;
        }
        if r.bitwise_portable_digest.as_ref().is_some_and(|digest| Some(digest) != baseline_bitwise) {
            diagnostics.push(format!("ci_agg_bitwise_mismatch: `{id}`"));
            bitwise_portable_digest = None;
        }
        if baseline_formats.is_some() && r.formats_output_digest.is_none() {
            diagnostics.push(format!("ci_agg_formats_missing: `{id}` has no formats output digest"));
        } else if r.formats_output_digest.as_ref() != baseline_formats {
            diagnostics.push(format!("ci_agg_formats_mismatch: `{id}` formats output differs"));
        }
    }
    let complete = diagnostics.is_empty() && lanes_missing.is_empty() && lanes_present.len() == EXPECTED_LANES.len();
    let qualified = complete && inactive_profiles.is_empty();
    let verdict = if qualified { "PASS" } else if complete { "NOT-ACTIVE" } else { "FAIL" };
    let dsr_config_digests = by_lane.iter().filter_map(|(id, receipt)| {
        receipt.dsr_config_digest.as_ref().map(|digest| (id.clone(), digest.clone()))
    }).collect();
    AggregateReceipt {
        evidence_class, candidate_rev, plan_rev, stack_lock_digest, toolchain, declared_profiles,
        resolved_profiles, inactive_profiles, profiles_digest, lanes_present, lanes_missing, dsr_config_digests,
        dsr_run_evidence: BTreeMap::new(), exact_digest, bitwise_portable_digest,
        formats_output_digest: baseline_formats.filter(|_| complete).cloned(),
        qualified, verdict: verdict.into(), diagnostics,
    }
}

fn synthetic_green_receipt(id: &str, tgt: &str, mode: &str) -> LaneReceipt {
    let checks: BTreeMap<String, String> = EXPECTED_REQUIRED_CHECKS.iter().map(|c| ((*c).to_owned(), "PASS".to_owned())).collect();
    LaneReceipt {
        evidence_class: "local_synthetic".into(), lane_id: id.into(), target: tgt.into(), mode: mode.into(),
        toolchain: EXPECTED_TOOLCHAIN.into(), candidate_rev: "deadbeef1234".into(),
        plan_rev: format!("blake3:{}", "1".repeat(64)), stack_lock_digest: format!("blake3:{}", "2".repeat(64)),
        declared_profiles: vec!["m0".into(), "m0-kill-fsql".into()],
        resolved_profiles: Some(vec!["m0".into(), "m0-kill-fsql".into()]),
        runner_operator: "owner".into(), runner_model_family: "gemini".into(),
        covered_build: false, roster_admitted: true, roster_digest: format!("blake3:{}", "3".repeat(64)), dsr_config_digest: None,
        core_summary_digest: None, formats_summary_digest: None,
        checks, check_layers_receipt_digest: None, profile_receipts: None,
        exact_digest: Some(format!("blake3:{}", "4".repeat(64))), bitwise_portable_digest: Some(format!("blake3:{}", "5".repeat(64))),
        formats_output_digest: Some(blake3::prefixed_digest(b"synthetic BD-013 formats output")),
        verdict: "PASS".into(), diagnostic: None,
    }
}

fn require_live_aggregate(agg: &mut AggregateReceipt, candidate_rev: Option<&str>) {
    let before = agg.diagnostics.len();
    if agg.evidence_class != "live_ci" {
        agg.diagnostics.push("ci_agg_live_required: aggregate requires live_ci lane receipts".into());
    }
    match candidate_rev.filter(|rev| !rev.trim().is_empty()) {
        None => agg.diagnostics.push("ci_agg_candidate_rev_required: --require-live requires --candidate-rev".into()),
        Some(rev) if agg.evidence_class == "live_ci" && agg.candidate_rev != rev => {
            agg.diagnostics.push("ci_agg_stale_lane: live lane candidate differs from the requested revision".into());
        }
        Some(_) => {}
    }
    if agg.diagnostics.len() != before {
        agg.qualified = false;
        agg.formats_output_digest = None;
        agg.verdict = "FAIL".into();
    }
}

fn verify_live_aggregate_inputs(
    agg: &AggregateReceipt, plan: &Path, lock: &Path, lanes: &Path, rulings: &Path,
) -> Result<(), String> {
    let plan_digest = read_ci_digest(plan, "ci_plan_read")?;
    if agg.plan_rev != plan_digest {
        return Err("ci_agg_stale_plan: live lane plan_rev differs from the checkout plan digest".into());
    }
    let lock_digest = read_ci_digest(lock, "ci_stack_lock_read")?;
    if agg.stack_lock_digest != lock_digest {
        return Err("ci_agg_stale_lock: live lane stack_lock_digest differs from the checkout lock digest".into());
    }
    let lanes_digest = read_ci_digest(lanes, "ci_lanes_read")?;
    let rulings_digest = read_ci_digest(rulings, "ci_rulings_read")?;
    let exact = compute_exact_digest(
        &agg.candidate_rev, &plan_digest, &lock_digest, &agg.resolved_profiles, &lanes_digest, &rulings_digest,
    );
    if agg.exact_digest.as_deref() != Some(exact.as_str()) {
        return Err("ci_agg_exact_unbound: live lane Exact digest differs from the checkout inputs".into());
    }
    Ok(())
}

fn verify_live_lane_roster(lane: &LaneReceipt, roster: &Path, raw: &str) -> Result<(), String> {
    if lane.dsr_config_digest.is_none() {
        return Err(format!("ci_agg_dsr_required: {} has no native dsr configuration digest", lane.lane_id));
    }
    if lane.roster_digest != blake3::prefixed_digest(raw.as_bytes()) {
        return Err(format!("ci_agg_stale_roster: {} roster digest differs from the checkout", lane.lane_id));
    }
    require_ci_roster_scope(raw, &roster.display().to_string(), &lane.runner_operator, &lane.runner_model_family)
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

fn parse_optional_scope(vals: &BTreeMap<&str, String>) -> Result<Option<bool>, String> {
    if let Some(s) = vals.get("--build-scope") {
        match s.as_str() {
            "covered" => Ok(Some(true)),
            "uncovered" => Ok(Some(false)),
            "auto" => Ok(None),
            other => Err(format!("invalid --build-scope `{other}`")),
        }
    } else if let Some(s) = vals.get("--declared-covered") {
        match s.as_str() {
            "true" => Ok(Some(true)),
            "false" => Ok(Some(false)),
            other => Err(format!("invalid --declared-covered `{other}`")),
        }
    } else {
        Ok(None)
    }
}

pub fn run(args: &[String]) -> ExitCode {
    let val_flags: BTreeSet<&str> = [
        "--check-matrix", "--check-adrs", "--emit-receipt", "--validate-receipt", "--aggregate-receipts",
        "--verify-fixtures", "--root", "--lanes", "--workflow", "--lane-driver", "--dsr-config", "--golden", "--roster", "--profiles",
        "--stack-lock", "--plan", "--workspace", "--metadata", "--runner-operator", "--runner-model-family",
        "--build-scope", "--declared-covered", "--lane", "--target", "--mode", "--candidate-rev",
        "--lane-job-result", "--plan-lint-result",
        "--evidence-class", "--checks-file", "--resolved-profiles", "--ka-sub-12-digest", "--formats-output-digest",
        "--verdict", "--diagnostic", "--out",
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
            "--json" | "--require-listed" | "--require-live" | "--require-ci" => { bools.insert(a); }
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
    let driver_path = PathBuf::from(get("--lane-driver", dsr_lanes::DRIVER));
    let verify_dsr_inputs = || dsr_lanes::verify_inputs(&root, &driver_path, Path::new(dsr_lanes::AGGREGATE));
    let golden_p = PathBuf::from(get("--golden", "data/golden/bd-008"));
    let roster_p = PathBuf::from(get("--roster", "docs/delivery/roster.toml"));
    let meta_p = vals.get("--metadata").map(PathBuf::from);

    match mode {
        "--verify-all" => {
            let mut errs = Vec::new();
            let lp = root.join(&lanes_p);
            let lanes_raw = match fs::read_to_string(&lp) {
                Ok(s) => s,
                Err(e) => { errs.push(format!("ci_lanes_read ({}): {e}", lp.display())); String::new() }
            };
            match fs::read_to_string(root.join(&golden_p).join("lanes.toml")) {
                Ok(gl) if gl != lanes_raw => errs.push("ci_lanes_golden_drift: docs/delivery/lanes.toml != data/golden/bd-008/lanes.toml".into()),
                Ok(_) => {}
                Err(e) => errs.push(format!("ci_lanes_golden_read: {e}")),
            }
            if !lanes_raw.is_empty() {
                match validate_lanes_toml(&lanes_raw, &lp.display().to_string()) {
                    Ok(_) => errs.extend(verify_dsr_inputs()),
                    Err(es) => errs.extend(es),
                }
            }
            errs.extend(validate_adr_dir(&root.join("docs/adr"), &root.join(&golden_p), Some(&root)));
            match fs::read_to_string(root.join(&roster_p)) {
                Ok(rr) => {
                    let label = roster_p.display().to_string();
                    let g = evaluate_lane_runner(&rr, &label, Some(&root), meta_p.as_deref(), ("owner", "claude"), Some(true), true);
                    if !g.admitted && let Some(d) = g.diagnostic {
                        errs.push(d);
                    }
                    if let Err(error) = require_ci_roster_scope(&rr, &label, "owner", "claude") {
                        errs.push(error);
                    }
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
                    Ok(cfg) => {
                        // Explicit historical fixtures still exercise the retired workflow parser.
                        if let Some(wf_path) = vals.get("--workflow") {
                            match fs::read_to_string(wf_path) {
                                Ok(wf) => errs.extend(validate_live_workflow(&wf, &cfg, wf_path)),
                                Err(e) => errs.push(format!("ci_wf_read ({wf_path}): {e}")),
                            }
                        } else {
                            errs.extend(verify_dsr_inputs());
                        }
                    }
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
            let declared_covered = match parse_optional_scope(&vals) {
                Ok(v) => v,
                Err(e) => { eprintln!("check-ci: {e}"); return ExitCode::from(2); }
            };
            let raw = match fs::read_to_string(&roster_p) { Ok(s) => s, Err(e) => return emit_result(json_out, "check-runner", &[format!("ci_roster_read: {e}")]) };
            let ws = vals.get("--workspace").map(PathBuf::from).or_else(|| Some(root.clone()));
            let operator = get("--runner-operator", "");
            let model = get("--runner-model-family", "");
            let label = roster_p.display().to_string();
            let mut res = evaluate_lane_runner(&raw, &label, ws.as_deref(), meta_p.as_deref(), (&operator, &model), declared_covered, bools.contains("--require-listed"));
            if res.admitted && bools.contains("--require-ci")
                && let Err(error) = require_ci_roster_scope(&raw, &label, &operator, &model)
            {
                res.admitted = false;
                res.mode = "ci_scope_refused".into();
                res.diagnostic = Some(error);
            }
            if json_out {
                println!("{{\"check\":\"check-ci\",\"mode\":\"check-runner\",\"admitted\":{},\"derived_covered\":{},\"admission_mode\":{},\"roster_digest\":{},\"covered_crates\":{},\"verdict\":{},\"diagnostic\":{}}}",
                    res.admitted, res.derived_covered, jstr(&res.mode), jstr(&res.roster_digest), str_array(&res.covered_crates_found),
                    jstr(if res.admitted { "PASS" } else { "FAIL" }), opt_str(res.diagnostic.as_deref()));
            } else if res.admitted { println!("check-ci (check-runner): PASS ({})", res.mode); }
            else { eprintln!("check-ci (check-runner): FAIL: {}", res.diagnostic.as_deref().unwrap_or("rejected")); }
            if res.admitted { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        "--emit-receipt" => {
            let out_p = PathBuf::from(get("--emit-receipt", ""));
            let evidence_class = get("--evidence-class", "local_synthetic");
            let rev = get("--candidate-rev", "0000000");
            let target = get("--target", "");
            let build_mode = get("--mode", "");
            let ws = vals.get("--workspace").map(PathBuf::from).unwrap_or_else(|| root.clone());
            if evidence_class == "live_ci" {
                if meta_p.is_some() {
                    return emit_result(json_out, "emit-receipt", &["ci_live_metadata: fixture metadata cannot produce a live receipt".into()]);
                }
                if vals.contains_key("--formats-output-digest") {
                    return emit_result(json_out, "emit-receipt", &["ci_formats_receipt: live formats output must come from the lane artifact".into()]);
                }
                if !vals.contains_key("--dsr-config") {
                    return emit_result(json_out, "emit-receipt", &["ci_dsr_config_required: live receipts require a committed dsr config".into()]);
                }
                if let Err(e) = observe_live_identity(&ws, &rev, &target) {
                    return emit_result(json_out, "emit-receipt", &[e]);
                }
            }
            let declared_covered = match parse_optional_scope(&vals) {
                Ok(v) => v,
                Err(e) => { eprintln!("check-ci: {e}"); return ExitCode::from(2); }
            };
            let roster_raw = match fs::read_to_string(&roster_p) {
                Ok(s) => s, Err(e) => return emit_result(json_out, "emit-receipt", &[format!("ci_roster_read ({}): {e}", roster_p.display())]),
            };
            let operator = get("--runner-operator", "");
            let model = get("--runner-model-family", "");
            let label = roster_p.display().to_string();
            let dsr_config_digest = match vals.get("--dsr-config") {
                Some(config) if evidence_class == "live_ci" => {
                    match dsr_lanes::verify_config(&root.join(config), &build_mode) {
                        Ok(digest) => Some(digest),
                        Err(error) => return emit_result(json_out, "emit-receipt", &[error]),
                    }
                }
                Some(_) => return emit_result(json_out, "emit-receipt", &["ci_dsr_config_live: dsr config requires live_ci".into()]),
                None => None,
            };
            let mut gate = evaluate_lane_runner(&roster_raw, &label, Some(&ws), meta_p.as_deref(), (&operator, &model), declared_covered, bools.contains("--require-listed"));
            if gate.admitted && dsr_config_digest.is_some()
                && let Err(error) = require_ci_roster_scope(&roster_raw, &label, &operator, &model)
            {
                gate.admitted = false;
                gate.diagnostic = Some(error);
            }
            let profiles_path = get("--profiles", "registries/build_profiles.toml");
            let profiles_raw = match fs::read_to_string(&profiles_path) {
                Ok(s) => s, Err(e) => return emit_result(json_out, "emit-receipt", &[format!("ci_profiles_read ({profiles_path}): {e}")]),
            };
            let declared_profiles = match toml_lite::parse(&profiles_raw) {
                Ok(d) => d.root.get("profile").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_table()?.get("id")?.as_str().map(str::to_owned)).collect::<Vec<_>>()).unwrap_or_default(),
                Err(e) => return emit_result(json_out, "emit-receipt", &[format!("ci_profiles_parse: {e}")]),
            };
            let mut resolved_profiles: Option<Vec<String>> = vals.get("--resolved-profiles")
                .map(|s| s.split(',').map(str::trim).filter(|p| !p.is_empty()).map(str::to_owned).collect::<Vec<_>>())
                .filter(|v| !v.is_empty());
            let plan_p = PathBuf::from(get("--plan", PLAN_PATH));
            let lock_p = PathBuf::from(get("--stack-lock", STACK_LOCK_PATH));
            let rulings_p = golden_p.join("lead-rulings.md");
            let (plan_rev, lock_dig, lanes_dig, rulings_dig) = match (
                read_ci_digest(&plan_p, "ci_plan_read"),
                read_ci_digest(&lock_p, "ci_stack_lock_read"),
                read_ci_digest(&lanes_p, "ci_lanes_read"),
                read_ci_digest(&rulings_p, "ci_rulings_read"),
            ) {
                (Ok(a), Ok(b), Ok(c), Ok(d)) => (a, b, c, d),
                (r1, r2, r3, r4) => {
                    let es: Vec<String> = [r1, r2, r3, r4].into_iter().filter_map(Result::err).collect();
                    return emit_result(json_out, "emit-receipt", &es);
                }
            };
            let mut checks = if let Some(cf) = vals.get("--checks-file") {
                match fs::read_to_string(cf) {
                    Ok(txt) => match parse_checks_kv(&txt, cf) {
                        Ok(m) => m,
                        Err(es) => return emit_result(json_out, "emit-receipt", &es),
                    },
                    Err(e) => return emit_result(json_out, "emit-receipt", &[format!("ci_checks_file_read ({cf}): {e}")]),
                }
            } else {
                BTreeMap::new()
            };
            let mut final_v = if !gate.admitted || checks.values().any(|v| v != "PASS") || get("--verdict", "PASS") != "PASS" { "FAIL" } else { "PASS" };
            let lane_id = get("--lane", "");
            let mut profile_receipts = None;
            let mut activation_diagnostic = None;
            if evidence_class == "live_ci" {
                if vals.contains_key("--resolved-profiles") {
                    return emit_result(json_out, "emit-receipt", &["ci_profile_receipt: live resolved profiles must come from gate artifacts".into()]);
                }
                resolved_profiles = Some(Vec::new());
                let evidence = parse_build_profiles_toml(&profiles_raw).and_then(|manifest| {
                    let evidence = profile_receipts::load(&out_p, &lane_id, &declared_profiles, &manifest.canonical_digest)?;
                    profile_receipts::verify_workspace(&evidence.inactive_profiles, &manifest, &ws)?;
                    Ok(evidence)
                });
                match evidence {
                    Ok(evidence) => {
                        resolved_profiles = Some(evidence.resolved_profiles(&declared_profiles));
                        if !evidence.inactive_profiles.is_empty() {
                            if final_v == "PASS" { final_v = "NOT-ACTIVE"; }
                            for name in profile_receipts::GATES {
                                if let Some(status) = checks.get_mut(name) && status == "PASS" {
                                    *status = "NOT-ACTIVE".into();
                                }
                            }
                        }
                        profile_receipts = Some(evidence);
                    }
                    Err(error) if final_v == "FAIL" => activation_diagnostic = Some(error),
                    Err(error) => return emit_result(json_out, "emit-receipt", &[error]),
                }
            }
            let ka_dig = get("--ka-sub-12-digest", "");
            let rp_for_hash = resolved_profiles.as_deref().unwrap_or(&[]);
            let (exact_digest, bitwise_portable_digest) = match compute_determinism_digests(&rev, &plan_rev, &lock_dig, rp_for_hash, &lanes_dig, &rulings_dig, &ka_dig) {
                Ok((exact, bitwise)) => (Some(exact), Some(bitwise)),
                Err(_) if evidence_class == "live_ci" && final_v == "FAIL" && ka_dig.is_empty() => (None, None),
                Err(e) => return emit_result(json_out, "emit-receipt", &[e]),
            };
            let mut r = LaneReceipt {
                evidence_class, lane_id,
                target, mode: build_mode, toolchain: EXPECTED_TOOLCHAIN.into(),
                candidate_rev: rev, plan_rev, stack_lock_digest: lock_dig,
                declared_profiles, resolved_profiles,
                runner_operator: operator, runner_model_family: model,
                covered_build: gate.derived_covered || declared_covered.unwrap_or(false),
                roster_admitted: gate.admitted, roster_digest: gate.roster_digest, dsr_config_digest,
                core_summary_digest: None, formats_summary_digest: None,
                checks, check_layers_receipt_digest: None, profile_receipts, exact_digest, bitwise_portable_digest,
                formats_output_digest: vals.get("--formats-output-digest").cloned(), verdict: final_v.into(),
                diagnostic: vals.get("--diagnostic").filter(|detail| !detail.is_empty()).cloned()
                    .or(gate.diagnostic).or(activation_diagnostic),
            };
            if r.evidence_class == "live_ci" && r.verdict != "FAIL" {
                if r.dsr_config_digest.is_some() {
                    match core_evidence::load(&root, &out_p, &r) {
                        Ok(digest) => r.core_summary_digest = Some(digest),
                        Err(error) => return emit_result(json_out, "emit-receipt", &[error]),
                    }
                }
                match read_formats_evidence(&root, &out_p, &r) {
                    Ok((digest, summary)) => {
                        r.formats_output_digest = Some(digest);
                        r.formats_summary_digest = summary;
                    }
                    Err(error) => return emit_result(json_out, "emit-receipt", &[error]),
                }
            }
            let rendered = render_lane_receipt_json(&r);
            if let Err(e) = parse_and_validate_lane_receipt(&rendered, "emitted") { return emit_result(json_out, "emit-receipt", &e); }
            if let Some(p) = out_p.parent() && !p.as_os_str().is_empty() {
                let _ = fs::create_dir_all(p);
            }
            if let Err(e) = fs::write(&out_p, format!("{rendered}\n")) { return emit_result(json_out, "emit-receipt", &[format!("ci_receipt_write: {e}")]); }
            if json_out { println!("{rendered}"); } else { println!("check-ci: wrote {} ({final_v})", out_p.display()); }
            ExitCode::SUCCESS
        }
        "--validate-receipt" => {
            let p = PathBuf::from(get("--validate-receipt", ""));
            let errs = read_verified_lane_receipt(&root, &p).and_then(|(_, lane)| {
                if let Some(evidence) = lane.profile_receipts {
                    let workspace = vals.get("--workspace").map_or(root.as_path(), Path::new);
                    let manifest = root.join(get("--profiles", "registries/build_profiles.toml"));
                    profile_receipts::verify_receipt_activation(
                        &evidence.inactive_profiles, &evidence.profiles_digest, workspace, &manifest,
                    ).map_err(|error| vec![error])?;
                }
                Ok(())
            }).err().unwrap_or_default();
            emit_result(json_out, "validate-receipt", &errs)
        }
        "--aggregate-receipts" => {
            let dir = PathBuf::from(get("--aggregate-receipts", ""));
            let lanes_path = root.join(&lanes_p);
            let cfg = match fs::read_to_string(&lanes_path).map_err(|e| vec![format!("ci_lanes_read: {e}")]).and_then(|s| validate_lanes_toml(&s, &lanes_path.display().to_string())) {
                Ok(c) => c, Err(es) => return emit_result(json_out, "aggregate-receipts", &es),
            };
            let entries = match fs::read_dir(&dir) { Ok(e) => e, Err(e) => return emit_result(json_out, "aggregate-receipts", &[format!("ci_agg_read_dir: {e}")]) };
            let mut paths: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path())
                .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json") && p.file_name().and_then(|s| s.to_str()) != Some("aggregate.json"))
                .collect();
            paths.sort();
            let mut receipts = Vec::new();
            let mut native_receipts = Vec::new();
            let mut read_errs = Vec::new();
            let aggregate_roster = root.join(&roster_p);
            let roster = fs::read_to_string(&aggregate_roster);
            let mut require_live = bools.contains("--require-live");
            for p in paths {
                match read_verified_lane_receipt(&root, &p) {
                    Ok((raw, lane)) => {
                        if lane.evidence_class == "live_ci" {
                            require_live = true;
                            if let Err(error) = roster.as_ref()
                                .map_err(|error| format!("ci_roster_read: {error}"))
                                .and_then(|roster| verify_live_lane_roster(&lane, &aggregate_roster, roster))
                            {
                                read_errs.push(error);
                            }
                            if lane.dsr_config_digest.is_some() {
                                native_receipts.push((lane, receipts.len()));
                            }
                        }
                        receipts.push((p.display().to_string(), raw));
                    }
                    Err(errors) => read_errs.extend(errors),
                }
            }
            let mut agg = aggregate_lane_receipts(&receipts, &cfg);
            if require_live {
                let candidate_rev = vals.get("--candidate-rev").map(String::as_str);
                require_live_aggregate(&mut agg, candidate_rev);
                if let Some(candidate) = candidate_rev {
                    for mode in ["debug", "release"] {
                        let mut lanes = native_receipts.iter().filter(|(lane, _)| lane.mode == mode).peekable();
                        if lanes.peek().is_none() { continue; }
                        match dsr_evidence::RunEvidence::load(&root, &dir, mode, candidate) {
                            Ok(run) => for (lane, index) in lanes {
                                match run.verify_lane(lane, &receipts[*index].1) {
                                    Ok(evidence) => { agg.dsr_run_evidence.insert(lane.lane_id.clone(), evidence); }
                                    Err(error) => read_errs.push(error),
                                }
                            },
                            Err(error) => read_errs.push(error),
                        }
                    }
                }
                if agg.verdict != "FAIL" && agg.dsr_run_evidence.len() != cfg.lanes.len() {
                    read_errs.push("ci_dsr_manifest_required: native aggregate requires run evidence for all four lanes".into());
                }
                if agg.verdict != "FAIL"
                    && let Err(error) = verify_live_aggregate_inputs(
                        &agg, &root.join(PLAN_PATH), &root.join(STACK_LOCK_PATH),
                        &lanes_path, &root.join(&golden_p).join("lead-rulings.md"),
                    )
                {
                    read_errs.push(error);
                }
                if agg.verdict != "FAIL" {
                    match current_revision(&root) {
                        Ok(head) if candidate_rev == Some(head.as_str()) => {
                            if let Err(error) = require_clean_checkout(&root) { read_errs.push(error); }
                        }
                        Ok(_) => read_errs.push("ci_agg_stale_lane: requested candidate differs from checkout HEAD".into()),
                        Err(error) => read_errs.push(error),
                    }
                    if vals.get("--plan-lint-result").map(String::as_str) != Some("success") {
                        read_errs.push("ci_agg_plan_lint_required: native aggregate requires successful plan_lint".into());
                    }
                }
                if let Some(digest) = &agg.profiles_digest
                    && candidate_rev == Some(agg.candidate_rev.as_str())
                {
                    let workspace = vals.get("--workspace").map_or(root.as_path(), Path::new);
                    let manifest = root.join(get("--profiles", "registries/build_profiles.toml"));
                    if let Err(error) = profile_receipts::verify_receipt_activation(
                        &agg.inactive_profiles, digest, workspace, &manifest,
                    ) {
                        read_errs.push(error);
                    }
                }
                for (argument, job) in [("--lane-job-result", "lane matrix"), ("--plan-lint-result", "plan_lint")] {
                    if let Some(result) = vals.get(argument) && result != "success" {
                        read_errs.push(format!("ci_agg_upstream_job_failed: {job} reported `{result}`"));
                    }
                }
            }
            if !read_errs.is_empty() {
                agg.diagnostics.extend(read_errs);
                agg.formats_output_digest = None;
                agg.qualified = false;
                agg.verdict = "FAIL".into();
            }
            let rendered = render_aggregate_receipt_json(&agg);
            if let Some(out) = vals.get("--out")
                && let Err(e) = fs::write(out, format!("{rendered}\n"))
            {
                return emit_result(json_out, "aggregate-receipts", &[format!("ci_agg_write ({out}): {e}")]);
            }
            if json_out { println!("{rendered}"); }
            else if agg.qualified { println!("check-ci (aggregate): PASS (4/4 lanes qualified)"); }
            else if agg.verdict == "NOT-ACTIVE" {
                println!("check-ci (aggregate): NOT-ACTIVE ({})", agg.inactive_profiles.keys().cloned().collect::<Vec<_>>().join(", "));
            }
            else { for d in &agg.diagnostics { eprintln!("check-ci (aggregate): FAIL: {d}"); } }
            if agg.verdict == "FAIL" || (require_live && !agg.qualified) { ExitCode::FAILURE } else { ExitCode::SUCCESS }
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

    const KA_SUB_12_PIN: &str = "blake3:e18996997d9e6b9e331ff801fb074d1c10c7b33f5f9b70b28e2ad91ee3f58bde";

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
        let errs = validate_live_workflow(&wf, &cfg, ".github/workflows/ci.yml");
        assert!(errs.is_empty(), "live ci.yml errors: {errs:?}");
    }

    #[test]
    fn live_workflow_rejects_unexecuted_checks_and_fixture_provenance() {
        let cfg = load_live_lanes();
        let workflow = fs::read_to_string(repo_root().join(".github/workflows/ci.yml")).unwrap();
        for (from, to, diagnostic) in [
            (r#"run_chk check-flags      "${XTASK_BIN}" check-flags --live --json"#,
             r#"echo "check-flags=PASS" >> ci-receipts/checks.kv"#, "ci_wf_check_execution"),
            (r#""${XTASK_BIN}" check-flags --live --json"#,
             r#""${XTASK_BIN}" check-flags --json"#, "ci_wf_check_execution"),
            (r#"if "$@"; then"#, "if true; then", "ci_wf_check_exit"),
            (r#"| tee "${PROFILE_REPORT_DIR}/check-layers.json""#,
             "", "ci_wf_check_execution"),
            (r#"            --require-live \"#, "", "ci_wf_live_aggregate"),
        ] {
            assert!(workflow.contains(from), "mutation source drift: {from}");
            let errs = validate_live_workflow(&workflow.replacen(from, to, 1), &cfg, "mutated");
            assert!(errs.iter().any(|e| e.contains(diagnostic)), "{from}: {errs:?}");
        }
    }

    #[test]
    fn live_workflow_rejects_workspace_gates_outside_top_level_execution() {
        let cfg = load_live_lanes();
        let workflow = fs::read_to_string(repo_root().join(".github/workflows/ci.yml")).unwrap();
        assert!(validate_live_workflow(&workflow, &cfg, "baseline").is_empty());
        let command = r#"          run_chk check-security   "${XTASK_BIN}" check-security --scaffold-receipt --root . --json"#;
        assert!(workflow.contains(command));
        for replacement in [
            format!("          if false; then\n{command}\n          fi"),
            format!("          false && \\\n{command}"),
            format!("          exit 0\n{command}"),
        ] {
            let changed = workflow.replacen(command, &replacement, 1);
            assert!(changed.contains(command));
            let errors = validate_live_workflow(&changed, &cfg, "skipped");
            assert!(errors.iter().any(|error| error == "ci_wf_check_execution (skipped): missing executable check-security gate"),
                "{replacement}: {errors:?}");
        }

        let quoted = "          run_chk check-layers bash -euo pipefail -c '\n";
        let changed = workflow.replacen(quoted, &format!("{quoted}            # ' ; exit 0 ; : '\n"), 1);
        assert_ne!(changed, workflow);
        let errors = validate_live_workflow(&changed, &cfg, "quoted");
        assert!(errors.iter().any(|error| error == "ci_wf_check_execution (quoted): missing executable check-layers gate"),
            "{errors:?}");
    }

    #[test]
    fn live_workflow_rejects_noop_gates_missing_validation_and_early_success() {
        let cfg = load_live_lanes();
        let workflow = fs::read_to_string(repo_root().join(".github/workflows/ci.yml")).unwrap();
        assert!(validate_live_workflow(&workflow, &cfg, "baseline").is_empty());
        for (command, step) in [
            (FOUNDATION_TEST_COMMAND, "foundation_contract_tests"),
            (XTASK_TEST_COMMAND, "xtask_tests"),
            (VALIDATE_LANE_COMMAND, "validate_lane_receipt"),
        ] {
            let mutated = workflow.replacen(command, ":", 1);
            assert_ne!(mutated, workflow, "{step} mutation is required");
            let errors = validate_live_workflow(&mutated, &cfg, "noop");
            assert!(errors.iter().any(|error| error == &format!(
                "ci_wf_check_execution (noop): missing executable {step} gate",
            )), "{step}: {errors:?}");
        }
        let validate_start = workflow.find("      - name: Validate the lane receipt").unwrap();
        let validate_end = workflow.find("      - name: Upload lane receipt").unwrap();
        let validate_step = &workflow[validate_start..validate_end];
        let missing = workflow.replacen(validate_step, "", 1);
        let errors = validate_live_workflow(&missing, &cfg, "missing");
        assert!(errors.iter().any(|error| error == "ci_wf_missing_gate (missing): required step lane.validate_lane_receipt"), "{errors:?}");

        let receipt_step = "      - name: Emit per-lane BDF-010 receipt";
        let reordered = missing.replacen(receipt_step, &format!("{validate_step}{receipt_step}"), 1);
        assert!(reordered.contains(validate_step));
        let errors = validate_live_workflow(&reordered, &cfg, "order");
        assert_eq!(errors, ["ci_wf_gate_order (order): required steps in lane are reordered or repeated"]);

        let aggregate_start = "          cargo run --locked -p xtask -- check-ci";
        let early_success = format!("          exit 0\n{aggregate_start}");
        for (from, to, diagnostic) in [
            (aggregate_start, early_success.as_str(), "ci_wf_live_aggregate"),
            ("          test -s ci-receipts/aggregate.json\n", "", "ci_wf_live_aggregate"),
            ("          if-no-files-found: error", "          if-no-files-found: warn", "ci_wf_aggregate_artifact"),
        ] {
            assert!(workflow.contains(from), "mutation source drift: {from}");
            let errors = validate_live_workflow(&workflow.replacen(from, to, 1), &cfg, "aggregate");
            assert!(errors.iter().any(|error| error.starts_with(diagnostic)), "{from}: {errors:?}");
        }
    }

    #[test]
    fn live_workflow_rejects_cargo_gates_that_only_echo_the_command() {
        let cfg = load_live_lanes();
        let workflow = fs::read_to_string(repo_root().join(".github/workflows/ci.yml")).unwrap();
        for (step, command) in [
            ("clippy_check", WORKSPACE_CLIPPY_COMMAND),
            ("fuzz_check", CODEC_FUZZ_CHECK_COMMAND),
            ("formats_tests", FORMATS_PROBE_COMMAND),
        ] {
            let changed = workflow.replacen(command, &format!("echo '{command}'"), 1);
            assert_ne!(changed, workflow, "missing command for {step}");
            let errors = validate_live_workflow(&changed, &cfg, "echoed");
            assert!(errors.iter().any(|error| error == &format!(
                "ci_wf_check_execution (echoed): missing executable {step} gate",
            )), "{step}: {errors:?}");
        }
    }

    #[test]
    fn live_workflow_refuses_formats_command_in_dead_branch() {
        let cfg = load_live_lanes();
        let workflow = fs::read_to_string(repo_root().join(".github/workflows/ci.yml")).unwrap();
        assert!(validate_live_workflow(&workflow, &cfg, "live").is_empty());
        let line = format!("          {FORMATS_PROBE_COMMAND}");
        let changed = workflow.replacen(&line, &format!("          if false; then\n  {line}\n          fi"), 1);
        assert_ne!(changed, workflow);
        let errors = validate_live_workflow(&changed, &cfg, "dead formats");
        assert!(errors.iter().any(|error| error == "ci_wf_check_execution (dead formats): missing executable formats_tests gate"), "{errors:?}");
    }

    #[test]
    fn live_lane_pass_requires_observed_identity_and_all_results() {
        let revision = "1".repeat(40);
        let target = "x86_64-unknown-linux-gnu";
        let toolchain = format!("{EXPECTED_TOOLCHAIN}-{target} (directory override)");
        assert!(validate_live_identity(&revision, &revision, &toolchain, target).is_ok());
        assert!(validate_live_identity(&revision, &"2".repeat(40), &toolchain, target).is_err());
        assert!(validate_live_identity("0000000", "0000000", &toolchain, target).is_err());
        assert!(validate_live_identity(&revision, &revision, "stable", target).is_err());

        let mut lane = synthetic_green_receipt("L1", target, "debug");
        lane.evidence_class = "live_ci".into();
        lane.candidate_rev = revision;
        lane.check_layers_receipt_digest = Some(blake3::prefixed_digest(b"m0,m0-kill-fsql\n"));
        let rendered = render_lane_receipt_json(&lane);
        assert!(parse_and_validate_lane_receipt(&rendered, "live").is_ok());
        let missing_provenance = rendered.replace(r#""results_provenance":"workflow_reported","#, "");
        let errs = parse_and_validate_lane_receipt(&missing_provenance, "no provenance").unwrap_err();
        assert!(errs.iter().any(|e| e.contains("ci_receipt_results_provenance")));
        let mut no_formats = lane.clone();
        no_formats.formats_output_digest = None;
        let errs = parse_and_validate_lane_receipt(&render_lane_receipt_json(&no_formats), "no formats proof").unwrap_err();
        assert!(errs.iter().any(|e| e.contains("ci_formats_receipt_digest")));
        lane.checks.remove("check-flags");
        let errs = parse_and_validate_lane_receipt(&render_lane_receipt_json(&lane), "no flags").unwrap_err();
        assert!(errs.iter().any(|e| e.contains("ci_live_required_check") && e.contains("check-flags")));
    }

    #[test]
    fn inactive_live_lanes_require_bound_profile_proofs_and_do_not_qualify() {
        let cfg = load_live_lanes();
        let mut lanes = EXPECTED_LANES.iter().map(|(id, target, mode, _)| {
            let mut lane = synthetic_green_receipt(id, target, mode);
            lane.evidence_class = "live_ci".into();
            lane.candidate_rev = "a".repeat(40);
            lane.resolved_profiles = Some(vec!["m0-kill-fsql".into()]);
            lane.verdict = "NOT-ACTIVE".into();
            for name in profile_receipts::GATES {
                lane.checks.insert(name.into(), "NOT-ACTIVE".into());
            }
            let digest = Json::Str(blake3::prefixed_digest(b"profile receipt test fixture"));
            let evidence = Json::Object(BTreeMap::from([
                ("activation_history".into(), Json::Str("current_workspace_snapshot_only".into())),
                ("profiles_digest".into(), digest.clone()),
                ("gate_digests".into(), Json::Object(profile_receipts::GATES.into_iter()
                    .map(|gate| (gate.to_owned(), digest.clone())).collect())),
                ("inactive_profiles".into(), json::parse(r#"{"m0":{"missing_packages":["fpline-runtime"],"missing_features":[]}}"#).unwrap()),
            ]));
            lane.profile_receipts = Some(profile_receipts::Evidence::parse(&evidence, &lane.declared_profiles).unwrap());
            lane
        }).collect::<Vec<_>>();
        let aggregate = |lanes: &[LaneReceipt]| {
            let raw = lanes.iter().map(|r| (format!("{}.json", r.lane_id), render_lane_receipt_json(r))).collect::<Vec<_>>();
            aggregate_lane_receipts(&raw, &cfg)
        };
        let result = aggregate(&lanes);
        assert_eq!(result.verdict, "NOT-ACTIVE");
        assert!(!result.qualified);
        assert_eq!(result.resolved_profiles, ["m0-kill-fsql"]);
        assert!(result.inactive_profiles.contains_key("m0"));

        let mut failed_lanes = lanes.clone();
        let failed = &mut failed_lanes[0];
        failed.verdict = "FAIL".into();
        failed.checks.insert("check-claims".into(), "FAIL".into());
        failed.exact_digest = None;
        failed.bitwise_portable_digest = None;
        failed.diagnostic = Some("claims check failed before the determinism probe".into());
        let failure = aggregate(&failed_lanes);
        assert_eq!(failure.verdict, "FAIL");
        assert!(!failure.qualified);
        assert_eq!(failure.inactive_profiles, result.inactive_profiles);
        assert!(failure.diagnostics.iter().any(|d| d.contains("claims check failed")));

        let lane = lanes.last_mut().unwrap();
        lane.profile_receipts.as_mut().unwrap().inactive_profiles.insert(
            "m0".into(), json::parse(r#"{"missing_packages":["fpline-service"],"missing_features":[]}"#).unwrap(),
        );
        let disagreement = aggregate(&lanes);
        assert_eq!(disagreement.verdict, "FAIL");
        assert!(disagreement.diagnostics.iter().any(|d| d.contains("ci_agg_activation_drift")));
        let lane = lanes.last_mut().unwrap();
        lane.checks.insert("check-scope".into(), "PASS".into());
        let mislabeled = aggregate(&lanes);
        assert_eq!(mislabeled.verdict, "FAIL");
        assert!(mislabeled.diagnostics.iter().any(|d| d.contains("`check-scope` disagrees with profile activation")));
    }

    #[test]
    fn live_workflow_rejects_disabled_and_misplaced_required_gates() {
        let cfg = load_live_lanes();
        let raw = fs::read_to_string(repo_root().join(".github/workflows/ci.yml")).unwrap();
        for (anchor, property, code) in [
            ("        id: workspace_checks\n", "        if: false\n", "ci_wf_disabled_gate"),
            ("        id: workspace_checks\n", "        \"if\": false\n", "ci_wf_disabled_gate"),
            ("        id: scaffold_check\n", "        if: ${{ false }}\n", "ci_wf_disabled_gate"),
            ("  lane:\n", "    if: ${{ 1 == 0 }}\n", "ci_wf_disabled_gate"),
            ("        id: core_tests\n", "        continue-on-error: true\n", "ci_wf_ignored_gate_failure"),
            ("        id: core_tests\n", "        'continue-on-error': true\n", "ci_wf_ignored_gate_failure"),
            ("        id: formats_tests\n", "        if: false\n", "ci_wf_disabled_gate"),
            ("        id: verify_aggregate\n", "        if: ${{ true && false }}\n", "ci_wf_disabled_gate"),
        ] {
            let changed = raw.replacen(anchor, &format!("{anchor}{property}"), 1);
            assert_ne!(raw, changed);
            let errs = validate_live_workflow(&changed, &cfg, "disabled");
            assert!(errs.iter().any(|e| e.contains(code)), "{property}: {errs:?}");
        }
        let flag = "            --require-live \\\n";
        let without = raw.replacen(flag, "", 1);
        let sibling = "      - name: Upload aggregate receipt\n";
        let changed = without.replacen(sibling, &format!("      - run: |\n          cargo run --locked -p xtask -- check-ci \\\n            --aggregate-receipts ci-receipts \\\n{flag}            --json\n\n{sibling}"), 1);
        assert!(changed.contains(flag));
        let errs = validate_live_workflow(&changed, &cfg, "misplaced");
        assert!(errs.iter().any(|e| e.contains("ci_wf_live_aggregate")), "{errs:?}");
    }

    #[test]
    fn live_workflow_refuses_unsupported_yaml_forms_at_their_source_lines() {
        let cfg = load_live_lanes();
        let raw = fs::read_to_string(repo_root().join(".github/workflows/ci.yml")).unwrap();
        let label = ".github/workflows/ci.yml";
        let core_id = "        id: core_tests\n";
        let property_offset = raw.find(core_id).expect("required core test step") + core_id.len();
        let core_start = raw.find("      - name: Run fpline-core determinism tests").expect("core step start");
        let core_end = core_start + raw[core_start..].find("\n\n").expect("core step end");
        let lint_start = raw.find("  plan_lint:\n").expect("last required job");
        let flow_step = concat!(
            "      - {name: Core tests,\n",
            "        id: core_tests\n",
            "        , if: false, run: 'cargo test -p fpline-core --test e2e_bd_012 bd012_probe_ka_sub_12'}",
        );
        let anchored_step = flow_step.replacen("- {", "- &core {", 1);

        for (start, end, replacement, form) in [
            (property_offset, property_offset, "        ? if\n        : false\n", "explicit key"),
            (property_offset, property_offset, "        \"\\x69f\": false\n", "escaped double-quoted key"),
            (property_offset, property_offset, "        !!str \"\\x69f\": false\n", "escaped double-quoted key"),
            (property_offset, property_offset, "        env: {\n          CORE: value\n        }\n", "flow mapping or sequence"),
            (core_start, core_end, flow_step, "flow mapping or sequence"),
            (core_start, core_end, &anchored_step, "flow mapping or sequence"),
            (lint_start, raw.len(), "  plan_lint: {runs-on: ubuntu-latest, steps: [{run: 'true'}]}\n", "flow mapping or sequence"),
        ] {
            let mut changed = raw.clone();
            changed.replace_range(start..end, replacement);
            let line = raw[..start].lines().count() + 1;
            let errs = validate_live_workflow(&changed, &cfg, label);
            assert_eq!(errs, [format!("ci_wf_unsupported_yaml_form ({label}:{line}): {form}")], "{replacement}");
        }
    }

    #[test]
    fn live_aggregate_refuses_synthetic_evidence() {
        let mut agg = aggregate_lane_receipts(&four_green_receipts(), &load_live_lanes());
        assert!(agg.qualified);
        let mut live = agg.clone();
        live.evidence_class = "live_ci".into();
        let revision = "a".repeat(40);
        live.candidate_rev = revision.clone();
        require_live_aggregate(&mut live, Some(&revision));
        assert!(live.qualified);
        let mut stale = live.clone();
        require_live_aggregate(&mut stale, Some(&"b".repeat(40)));
        assert!(!stale.qualified && stale.diagnostics.iter().any(|d| d.starts_with("ci_agg_stale_lane:")));
        require_live_aggregate(&mut live, None);
        assert!(!live.qualified && live.diagnostics == ["ci_agg_candidate_rev_required: --require-live requires --candidate-rev"]);
        require_live_aggregate(&mut agg, Some(&revision));
        assert!(!agg.qualified && agg.verdict == "FAIL");
    }

    #[test]
    fn standalone_live_aggregate_refuses_missing_candidate_argument() {
        let tmp = std::env::temp_dir().join(format!("fpline_bd008_missing_candidate_{}", std::process::id()));
        fs::create_dir(&tmp).unwrap();
        let out = tmp.join("aggregate.json");
        let args = [
            "--root".into(), repo_root().display().to_string(),
            "--aggregate-receipts".into(), tmp.display().to_string(),
            "--require-live".into(), "--out".into(), out.display().to_string(), "--json".into(),
        ];
        let exit = run(&args);
        let receipt = json::parse(&fs::read_to_string(out).unwrap()).unwrap();
        fs::remove_dir_all(&tmp).unwrap();
        assert_eq!(exit, ExitCode::FAILURE);
        assert_eq!(receipt.get("qualified").and_then(Json::as_bool), Some(false));
        let diagnostics = receipt.get("diagnostics").and_then(Json::as_array).unwrap();
        assert!(diagnostics.iter().any(|diag| diag.as_str() == Some("ci_agg_candidate_rev_required: --require-live requires --candidate-rev")),
            "{diagnostics:?}");
    }

    #[test]
    fn live_aggregate_rejects_unanimous_stale_plan_and_unbound_exact() {
        let root = repo_root();
        let cfg = load_live_lanes();
        let plan = root.join(PLAN_PATH);
        let lock = root.join(STACK_LOCK_PATH);
        let lanes = root.join("docs/delivery/lanes.toml");
        let rulings = root.join("data/golden/bd-008/lead-rulings.md");
        let plan_digest = read_ci_digest(&plan, "plan").unwrap();
        let lock_digest = read_ci_digest(&lock, "lock").unwrap();
        let lanes_digest = read_ci_digest(&lanes, "lanes").unwrap();
        let rulings_digest = read_ci_digest(&rulings, "rulings").unwrap();
        let fixture_digest = Json::Str(blake3::prefixed_digest(b"profile receipt fixture"));
        let evidence = Json::Object(BTreeMap::from([
            ("activation_history".into(), Json::Str("current_workspace_snapshot_only".into())),
            ("profiles_digest".into(), fixture_digest.clone()),
            ("gate_digests".into(), Json::Object(profile_receipts::GATES.into_iter()
                .map(|gate| (gate.to_owned(), fixture_digest.clone())).collect())),
            ("inactive_profiles".into(), Json::Object(BTreeMap::new())),
        ]));
        let aggregate = |reported_plan: &str, exact_override: Option<&str>| {
            let receipts = EXPECTED_LANES.iter().map(|(id, target, mode, _)| {
                let mut lane = synthetic_green_receipt(id, target, mode);
                lane.evidence_class = "live_ci".into();
                lane.candidate_rev = "a".repeat(40);
                lane.plan_rev = reported_plan.into();
                lane.stack_lock_digest = lock_digest.clone();
                lane.covered_build = true;
                lane.dsr_config_digest = Some(dsr_lanes::verify_config(&root.join(dsr_lanes::config_path(mode)), mode).unwrap());
                lane.core_summary_digest = Some(blake3::prefixed_digest(b"core summary fixture"));
                lane.formats_summary_digest = Some(blake3::prefixed_digest(b"formats summary fixture"));
                for name in dsr_lanes::REQUIRED_STEPS {
                    lane.checks.insert((*name).into(), "PASS".into());
                }
                lane.profile_receipts = Some(profile_receipts::Evidence::parse(&evidence, &lane.declared_profiles).unwrap());
                let exact = compute_exact_digest(
                    &lane.candidate_rev, reported_plan, &lock_digest, &lane.declared_profiles, &lanes_digest, &rulings_digest,
                );
                lane.exact_digest = Some(exact_override.map_or(exact, str::to_owned));
                (format!("{id}.json"), render_lane_receipt_json(&lane))
            }).collect::<Vec<_>>();
            let agg = aggregate_lane_receipts(&receipts, &cfg);
            assert!(agg.qualified, "the four lanes must agree before checkout binding: {:?}", agg.diagnostics);
            verify_live_aggregate_inputs(&agg, &plan, &lock, &lanes, &rulings)
        };
        assert!(aggregate(&plan_digest, None).is_ok());
        let stale = blake3::prefixed_digest(b"past plan");
        let error = aggregate(&stale, None).unwrap_err();
        assert!(error.starts_with("ci_agg_stale_plan:"), "{error}");
        let error = aggregate(&plan_digest, Some(&stale)).unwrap_err();
        assert!(error.starts_with("ci_agg_exact_unbound:"), "{error}");
    }

    #[test]
    fn hosted_receipt_and_stale_roster_cannot_qualify_native_aggregate() {
        let roster = repo_root().join("docs/delivery/roster.toml");
        let raw = fs::read_to_string(&roster).unwrap();
        let mut lane = synthetic_green_receipt("L1", "x86_64-unknown-linux-gnu", "debug");
        lane.evidence_class = "live_ci".into();
        let error = verify_live_lane_roster(&lane, &roster, &raw).unwrap_err();
        assert!(error.starts_with("ci_agg_dsr_required:"));
        lane.dsr_config_digest = Some(blake3::prefixed_digest(b"native config fixture"));
        let error = verify_live_lane_roster(&lane, &roster, &raw).unwrap_err();
        assert!(error.starts_with("ci_agg_stale_roster:"));
        lane.roster_digest = blake3::prefixed_digest(raw.as_bytes());
        lane.runner_model_family = "claude".into();
        assert!(verify_live_lane_roster(&lane, &roster, &raw).is_ok());
        lane.runner_model_family = "gemini".into();
        let error = verify_live_lane_roster(&lane, &roster, &raw).unwrap_err();
        assert!(error.starts_with("ci_runner_missing_ci_scope:"));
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

    // --- Finding 8.1 negatives: empty checks, missing required check, NOT-RUN value ---
    #[test]
    fn finding_8_1_required_checks_and_not_run_rejected() {
        let cfg = load_live_lanes();

        let empty_raw = fs::read_to_string(repo_root().join("data/fixtures/bd-008/receipt_empty_checks.json")).expect("empty fixture");
        let mut r_empty = four_green_receipts();
        r_empty[0] = ("L1.json".into(), empty_raw);
        let a_empty = aggregate_lane_receipts(&r_empty, &cfg);
        assert!(!a_empty.qualified && a_empty.diagnostics.iter().any(|d| d.contains("ci_agg_empty_checks")));
        assert!(a_empty.diagnostics.iter().any(|d| d.contains("ci_agg_missing_required_check")));
        assert_no_product_refusal(&a_empty.diagnostics);

        let miss_raw = fs::read_to_string(repo_root().join("data/fixtures/bd-008/receipt_missing_required_check.json")).expect("missing check fixture");
        let mut r_miss = four_green_receipts();
        r_miss[1] = ("L2.json".into(), miss_raw);
        let a_miss = aggregate_lane_receipts(&r_miss, &cfg);
        assert!(!a_miss.qualified);
        assert_eq!(a_miss.diagnostics.len(), 1, "expected only missing check-deps error: {:?}", a_miss.diagnostics);
        assert!(a_miss.diagnostics[0].contains("ci_agg_missing_required_check") && a_miss.diagnostics[0].contains("check-deps"));
        assert_no_product_refusal(&a_miss.diagnostics);

        let kv_err = parse_checks_kv("check-roster=PASS\ncheck-deps=NOT-RUN\n", "checks.kv").expect_err("NOT-RUN must fail");
        assert_eq!(kv_err.len(), 1);
        assert!(kv_err[0].contains("ci_checks_invalid_value") && kv_err[0].contains("NOT-RUN"));
        assert_no_product_refusal(&kv_err);
    }

    // --- Finding 8.2 negatives: absent resolved_profiles, needs.lane.result ---
    #[test]
    fn finding_8_2_resolved_profiles_absent_and_needs_lane_result() {
        let mut r = synthetic_green_receipt("L1", "x86_64-unknown-linux-gnu", "debug");
        r.resolved_profiles = None;
        let rendered = render_lane_receipt_json(&r);
        assert!(!rendered.contains("resolved_profiles"), "absent resolved_profiles must not appear in JSON");
        let errs = parse_and_validate_lane_receipt(&rendered, "no_resolved").expect_err("missing resolved_profiles must fail");
        assert!(errs.iter().any(|e| e.contains("resolved_profiles")));
        assert_no_product_refusal(&errs);

        let cfg = load_live_lanes();
        let wf_raw = fs::read_to_string(repo_root().join("data/fixtures/bd-008/ci_missing_needs_lane_result.yml")).expect("wf");
        let wf_errs = validate_workflow_yaml(&wf_raw, &cfg, "ci_missing_needs_lane_result.yml");
        assert_eq!(wf_errs.len(), 1, "expected only needs.lane.result error, got: {wf_errs:?}");
        assert!(wf_errs[0].contains("ci_wf_aggregate_needs_result"));
        assert_no_product_refusal(&wf_errs);
    }

    // --- Finding 8.3 negatives: real KA-SUB-12 divergence breaks aggregate, invalid digest rejected ---
    #[test]
    fn finding_8_3_ka_sub_12_divergence_fails_aggregate() {
        let bad = compute_determinism_digests("abc1234", "blake3:1", "blake3:2", &["m0".into()], "blake3:3", "blake3:4", "not-a-digest");
        assert!(bad.expect_err("invalid KA digest must error").contains("ci_ka_sub_12_digest_invalid"));

        let d_x86 = compute_determinism_digests("abc1234", &format!("blake3:{}", "1".repeat(64)), &format!("blake3:{}", "2".repeat(64)), &["m0".into(), "m0-kill-fsql".into()], &format!("blake3:{}", "3".repeat(64)), &format!("blake3:{}", "4".repeat(64)), KA_SUB_12_PIN).expect("valid x86");
        let diverged_ka = format!("blake3:{}", "f".repeat(64));
        let d_arm = compute_determinism_digests("abc1234", &format!("blake3:{}", "1".repeat(64)), &format!("blake3:{}", "2".repeat(64)), &["m0".into(), "m0-kill-fsql".into()], &format!("blake3:{}", "3".repeat(64)), &format!("blake3:{}", "4".repeat(64)), &diverged_ka).expect("valid arm");
        assert_eq!(d_x86.0, d_arm.0, "exact_digest matches on same static inputs");
        assert_ne!(d_x86.1, d_arm.1, "bitwise_portable_digest MUST diverge when KA-SUB-12 output diverges");

        let cfg = load_live_lanes();
        let mut recs = four_green_receipts();
        let mut l3 = synthetic_green_receipt("L3", "aarch64-apple-darwin", "debug");
        l3.bitwise_portable_digest = Some(d_arm.1);
        recs[2] = ("L3.json".into(), render_lane_receipt_json(&l3));
        let agg = aggregate_lane_receipts(&recs, &cfg);
        assert!(!agg.qualified && agg.diagnostics.iter().any(|d| d.contains("ci_agg_bitwise_mismatch")));
        assert_no_product_refusal(&agg.diagnostics);
    }

    // --- Findings 8.4 & 8.5 negatives: cargo metadata covered-crate derivation via [dependencies.x] table syntax ---
    #[test]
    fn finding_8_4_and_8_5_derived_scope_catches_fsqlite_core_table_dep() {
        let tmp = std::env::temp_dir().join(format!("fpline_bd008_meta_cov_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("vendor_fsqlite/src")).expect("mkdir vendor");
        fs::create_dir_all(tmp.join("xtask/src")).expect("mkdir xtask");
        fs::write(tmp.join("Cargo.toml"), "[workspace]\nmembers = [\"xtask\", \"vendor_fsqlite\"]\nresolver = \"2\"\n").expect("ws toml");
        fs::write(tmp.join("vendor_fsqlite/Cargo.toml"), "[package]\nname = \"fsqlite-core\"\nversion = \"0.1.0\"\nedition = \"2021\"\n").expect("vendor toml");
        fs::write(tmp.join("vendor_fsqlite/src/lib.rs"), "").expect("vendor lib");
        fs::write(tmp.join("xtask/Cargo.toml"), "[package]\nname = \"xtask\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies.x]\npackage = \"fsqlite-core\"\npath = \"../vendor_fsqlite\"\n").expect("xtask toml");
        fs::write(tmp.join("xtask/src/lib.rs"), "").expect("xtask lib");

        let roster = fs::read_to_string(repo_root().join("docs/delivery/roster.toml")).expect("roster");
        // Pure derived mode (no --require-listed): unlisted runner MUST be blocked because fsqlite-core resolved.
        let g_derived = evaluate_lane_runner(&roster, "roster.toml", Some(&tmp), None, ("github-actions", "none"), None, false);
        assert!(!g_derived.admitted && g_derived.derived_covered);
        assert!(g_derived.covered_crates_found.contains(&"fsqlite-core".to_owned()));
        assert!(g_derived.diagnostic.as_deref().unwrap_or("").contains("ci_runner_absent_from_roster"));

        // Declared uncovered contradicting cargo metadata MUST also fail closed.
        let g_decl = evaluate_lane_runner(&roster, "roster.toml", Some(&tmp), None, ("owner", "gemini"), Some(false), false);
        assert!(!g_decl.admitted && g_decl.derived_covered);
        assert!(g_decl.diagnostic.as_deref().unwrap_or("").contains("ci_covered_crate_without_covered_gate"));

        let _ = fs::remove_dir_all(&tmp);
    }

    // --- Findings 8.6, 8.7, 8.8 workflow negatives (cargo-deny env-only, fixture in live_ci, comment bypass) ---
    #[test]
    fn workflow_negatives_and_comment_bypass_blocked() {
        let cfg = load_live_lanes();
        for (file, exp_code) in [
            ("ci_missing_cargo_deny_guard.yml", "ci_wf_cargo_deny_require"),
            ("ci_cargo_deny_env_only.yml", "ci_wf_cargo_deny_pipeline"),
            ("ci_roster_after_test.yml", "ci_wf_roster_order"),
            ("ci_fixture_in_live_ci.yml", "ci_wf_fixture_in_live_ci"),
        ] {
            let raw = fs::read_to_string(repo_root().join("data/fixtures/bd-008").join(file)).expect(file);
            let errs = validate_workflow_yaml(&raw, &cfg, file);
            assert_eq!(errs.len(), 1, "{file}: expected exactly 1 error ({exp_code}), got: {errs:?}");
            assert!(errs[0].contains(exp_code), "{file}: expected {exp_code}, got: {errs:?}");
            assert_no_product_refusal(&errs);
        }

        // Comment-bypass attempt on ci_roster_after_test.yml MUST still fail with ci_wf_roster_order.
        let roster_late = fs::read_to_string(repo_root().join("data/fixtures/bd-008/ci_roster_after_test.yml")).expect("wf");
        let comment_bypass = format!("# check-roster --check-runner check-scaffold\n{roster_late}");
        let e_cb = validate_workflow_yaml(&comment_bypass, &cfg, "comment_bypass.yml");
        assert_eq!(e_cb.len(), 1, "comment bypass must still yield only ci_wf_roster_order, got: {e_cb:?}");
        assert!(e_cb[0].contains("ci_wf_roster_order"));

        let mut wf_cov = fs::read_to_string(repo_root().join(".github/workflows/ci.yml")).expect("live wf");
        wf_cov.push_str("\n      - run: |\n          cargo build \\\n            -p fsqlite-core\n");
        let e_cov = validate_workflow_yaml(&wf_cov, &cfg, "seeded_covered_wf.yml");
        assert_eq!(e_cov.len(), 1, "expected only covered-build error, got: {e_cov:?}");
        assert!(e_cov[0].contains("ci_wf_covered_build"));
    }

    // --- Finding 8.8 unmasked ADR guards & missing source files ---
    #[test]
    fn lead_adr_requires_operative_exit7_and_visible_provenance() {
        let root = repo_root();
        let lead4 = fs::read_to_string(root.join("docs/adr/ADR-LEAD-04.md")).unwrap();
        assert!(validate_single_adr("ADR-LEAD-04", &lead4).is_empty());
        let wrong = lead4.replacen("**`7`**", "**`70`**", 1);
        assert_ne!(wrong, lead4);
        let errors = validate_single_adr("ADR-LEAD-04", &wrong);
        assert!(errors.iter().any(|error| error.starts_with("adr_lead_04_wrong_exit_code") && error.ends_with("70")), "{errors:?}");

        let lead8 = fs::read_to_string(root.join("docs/adr/ADR-LEAD-08.md")).unwrap();
        assert!(validate_single_adr("ADR-LEAD-08", &lead8).is_empty());
        let origin = lead8.lines().find(|line| line.contains("planning/review/R9_LEAD_DECISIONS.md") && line.contains("L9-03")).unwrap();
        let hidden = lead8.replacen(origin, &format!("<!--\n{origin}\n-->"), 1);
        assert_ne!(hidden, lead8);
        let errors = validate_single_adr("ADR-LEAD-08", &hidden);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].starts_with("adr_provenance_missing"), "{errors:?}");
    }

    #[test]
    fn lead_adr_and_rng_unmasked_guards() {
        let f1 = fs::read_to_string(repo_root().join("data/fixtures/bd-008/adr_lead_01_bad_rts.md")).expect("f1");
        assert!(validate_single_adr("ADR-LEAD-01", &f1).iter().any(|e| e.contains("adr_lead_01_forbidden_rts_authorized")));

        let f4 = fs::read_to_string(repo_root().join("data/fixtures/bd-008/adr_lead_04_bad_exit3.md")).expect("f4");
        assert!(validate_single_adr("ADR-LEAD-04", &f4).iter().any(|e| e.contains("adr_lead_04_wrong_exit_code")));

        // ADR-LEAD-05 guard A (non-305 code) isolated:
        let f5a = fs::read_to_string(repo_root().join("data/fixtures/bd-008/adr_lead_05_bad_dedicated_code.md")).expect("f5a");
        let e5a = validate_single_adr("ADR-LEAD-05", &f5a);
        assert_eq!(e5a.len(), 1, "ADR-LEAD-05 guard A must trip alone, got: {e5a:?}");
        assert!(e5a[0].contains("adr_lead_05_non_305_refusal_code"));

        // ADR-LEAD-05 guard B (missing no-dedicated prohibition) isolated:
        let f5b = fs::read_to_string(repo_root().join("data/fixtures/bd-008/adr_lead_05_missing_no_dedicated.md")).expect("f5b");
        let e5b = validate_single_adr("ADR-LEAD-05", &f5b);
        assert_eq!(e5b.len(), 1, "ADR-LEAD-05 guard B must trip alone, got: {e5b:?}");
        assert!(e5b[0].contains("adr_lead_05_missing_no_dedicated_clause"));

        // ADR-RNG-01 token guard vs semantic truncation guard isolated (each trips alone):
        let fr_tok = fs::read_to_string(repo_root().join("data/fixtures/bd-008/adr_rng_01_missing_truncation.md")).expect("fr_tok");
        let er_tok = validate_single_adr("ADR-RNG-01", &fr_tok);
        assert_eq!(er_tok.len(), 1, "ADR-RNG-01 token guard must trip alone, got: {er_tok:?}");
        assert!(er_tok[0].contains("adr_clause_missing"), "expected adr_clause_missing, got: {er_tok:?}");

        let fr_sem = fs::read_to_string(repo_root().join("data/fixtures/bd-008/adr_rng_01_shared_key_truncation.md")).expect("fr_sem");
        let er_sem = validate_single_adr("ADR-RNG-01", &fr_sem);
        assert_eq!(er_sem.len(), 1, "ADR-RNG-01 semantic truncation guard must trip alone, got: {er_sem:?}");
        assert!(er_sem[0].contains("adr_rng_01_truncation"), "expected adr_rng_01_truncation, got: {er_sem:?}");

        // Provenance ADRs:
        let f3 = fs::read_to_string(repo_root().join("data/fixtures/bd-008/adr_lead_03_missing_provenance.md")).expect("f3");
        assert!(validate_single_adr("ADR-LEAD-03", &f3).iter().any(|e| e.contains("adr_provenance_missing")));
        let f8 = fs::read_to_string(repo_root().join("data/fixtures/bd-008/adr_lead_08_missing_l9_03.md")).expect("f8");
        assert!(validate_single_adr("ADR-LEAD-08", &f8).iter().any(|e| e.contains("adr_provenance_missing")));

        // Missing ASSEMBLY_NOTES.md / R9_LEAD_DECISIONS.md MUST fail closed (never silently skip):
        let empty_root = std::env::temp_dir().join(format!("fpline_bd008_empty_root_{}", std::process::id()));
        let _ = fs::create_dir_all(&empty_root);
        let root = repo_root();
        let miss_src = validate_adr_dir(&root.join("docs/adr"), &root.join("data/golden/bd-008"), Some(&empty_root));
        assert!(miss_src.iter().any(|e| e.contains("golden_rulings_source_read") && e.contains("ASSEMBLY_NOTES.md")));
        assert!(miss_src.iter().any(|e| e.contains("golden_rulings_source_read") && e.contains("R9_LEAD_DECISIONS.md")));
        let _ = fs::remove_dir_all(&empty_root);
    }

    #[test]
    fn receipt_labels_and_lane_roster_first() {
        let raw = fs::read_to_string(repo_root().join("data/fixtures/bd-008/receipt_missing_toolchain.json")).expect("fixture");
        let errs = parse_and_validate_lane_receipt(&raw, "receipt_missing_toolchain.json").expect_err("must reject missing toolchain");
        assert!(errs.iter().any(|e| e.contains("toolchain")));
        assert_no_product_refusal(&errs);

        let roster = fs::read_to_string(repo_root().join("docs/delivery/roster.toml")).expect("roster");
        let gate = evaluate_lane_runner(&roster, "roster.toml", Some(&repo_root()), None, ("unlisted-party", "unknown-model"), Some(true), true);
        assert!(!gate.admitted && gate.diagnostic.as_deref().unwrap_or("").contains("ci_runner_absent_from_roster"));

        let g_m0 = evaluate_lane_runner(&roster, "roster.toml", Some(&repo_root()), None, ("owner", "claude"), Some(true), true);
        assert!(g_m0.admitted && g_m0.derived_covered, "native covered runner must be admitted: {g_m0:?}");
        assert!(g_m0.covered_crates_found.iter().any(|name| name == "asupersync"));
        assert!(g_m0.covered_crates_found.iter().any(|name| name == "fsqlite"));
        assert!(!g_m0.covered_crates_found.iter().any(|name| name.starts_with("frankensim")));
        assert!(require_ci_roster_scope(&roster, "roster.toml", "owner", "claude").is_ok());
        assert!(require_ci_roster_scope(&roster, "roster.toml", "owner", "gemini").is_err());
        let undeclared = evaluate_lane_runner(&roster, "roster.toml", Some(&repo_root()), None, ("owner", "claude"), Some(false), false);
        assert!(!undeclared.admitted && undeclared.mode == "covered_crates_unclaimed");

        let cfg = load_live_lanes();
        let bad_l1 = fs::read_to_string(repo_root().join("data/fixtures/bd-008/receipt_unadmitted_runner.json")).expect("fixture");
        let mut receipts = four_green_receipts();
        receipts[0] = ("L1.json".into(), bad_l1);
        let agg = aggregate_lane_receipts(&receipts, &cfg);
        assert!(!agg.qualified && agg.diagnostics.iter().any(|d| d.contains("ci_agg_roster_refused")));
    }

    #[test]
    fn metamorphic_matrix_and_aggregate_and_rerun() {
        let live = load_live_lanes();
        let raw = fs::read_to_string(repo_root().join("data/fixtures/bd-008/lanes_reordered.toml")).expect("fixture");
        assert_eq!(live.lanes, validate_lanes_toml(&raw, "lanes_reordered.toml").expect("valid").lanes);

        let full = four_green_receipts();
        assert!(aggregate_lane_receipts(&full, &live).qualified);
        for drop_idx in 0..4 {
            let subset: Vec<_> = full.iter().enumerate().filter(|(i, _)| *i != drop_idx).map(|(_, v)| v.clone()).collect();
            let agg = aggregate_lane_receipts(&subset, &live);
            assert!(!agg.qualified && agg.lanes_missing.len() == 1);
        }

        let d1 = compute_determinism_digests("abc1234", "blake3:1", "blake3:2", &["m0".into(), "m0-kill-fsql".into()], "blake3:3", "blake3:4", KA_SUB_12_PIN).expect("d1");
        let d2 = compute_determinism_digests("abc1234", "blake3:1", "blake3:2", &["m0-kill-fsql".into(), "m0".into()], "blake3:3", "blake3:4", KA_SUB_12_PIN).expect("d2");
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

        let mut r2 = four_green_receipts();
        r2[1] = ("L2.json".into(), fs::read_to_string(repo_root().join("data/fixtures/bd-008/receipt_l2_stale_lock.json")).expect("l2"));
        let a2 = aggregate_lane_receipts(&r2, &cfg);
        assert!(!a2.qualified && a2.diagnostics.iter().any(|d| d.contains("ci_agg_stale_lane")));
    }

    #[test]
    fn live_repo_ci_adrs_golden_and_fixtures_clean() {
        let root = repo_root();
        let cfg = load_live_lanes();
        let adr_errs = validate_adr_dir(&root.join("docs/adr"), &root.join("data/golden/bd-008"), Some(&root));
        assert!(adr_errs.is_empty(), "live ADR/golden errs: {adr_errs:?}");
        let (pinned, cases) = verify_fixtures_dir(&root.join("data/fixtures/bd-008"), &cfg).expect("fixture suite clean");
        assert_eq!((pinned, cases), (21, 21));
    }

    #[test]
    fn aggregate_needs_parser_accepts_flow_and_block_and_requires_lane_and_plan_lint() {
        let cfg = load_live_lanes();
        let live = fs::read_to_string(repo_root().join(".github/workflows/ci.yml")).expect("live ci.yml");

        // Reordered flow sequence `needs: [plan_lint, lane]` passes.
        let reordered = live.replacen("needs: [lane, plan_lint]", "needs: [plan_lint, lane]", 1);
        assert_ne!(reordered, live);
        assert!(
            validate_workflow_yaml(&reordered, &cfg, "reordered.yml").is_empty(),
            "reordered flow needs must pass"
        );

        // YAML block sequence passes.
        let block = live.replacen(
            "needs: [lane, plan_lint]",
            "needs:\n      - plan_lint\n      - lane",
            1,
        );
        assert_ne!(block, live);
        assert!(
            validate_workflow_yaml(&block, &cfg, "block.yml").is_empty(),
            "YAML block sequence needs must pass"
        );

        // Missing `plan_lint` fails with ONLY `ci_wf_aggregate_job`.
        let only_lane = live.replacen("needs: [lane, plan_lint]", "needs: [lane]", 1);
        let e1 = validate_workflow_yaml(&only_lane, &cfg, "only_lane.yml");
        assert_eq!(e1.len(), 1, "expected only ci_wf_aggregate_job, got: {e1:?}");
        assert!(e1[0].contains("ci_wf_aggregate_job"));

        // Missing `lane` fails with ONLY `ci_wf_aggregate_job`.
        let only_pl = live.replacen("needs: [lane, plan_lint]", "needs: plan_lint", 1);
        let e2 = validate_workflow_yaml(&only_pl, &cfg, "only_plan_lint.yml");
        assert_eq!(e2.len(), 1, "expected only ci_wf_aggregate_job, got: {e2:?}");
        assert!(e2[0].contains("ci_wf_aggregate_job"));

        // Dropping `needs.plan_lint.result` fails with ONLY `ci_wf_aggregate_needs_result`.
        let no_pl_res = live.replace("needs.plan_lint.result", "needs.other.result");
        assert_ne!(no_pl_res, live);
        let e3 = validate_workflow_yaml(&no_pl_res, &cfg, "no_pl_result.yml");
        assert_eq!(e3.len(), 1, "expected only ci_wf_aggregate_needs_result, got: {e3:?}");
        assert!(e3[0].contains("ci_wf_aggregate_needs_result"));

        // Dropping the excluded fuzz package compile-check fails with ONLY `ci_wf_fuzz_check`.
        let no_fuzz = live.replace(
            "cargo check --locked --manifest-path crates/fpline-formats/fuzz/Cargo.toml --all-targets",
            "true",
        );
        assert_ne!(no_fuzz, live);
        let e4 = validate_workflow_yaml(&no_fuzz, &cfg, "no_fuzz.yml");
        assert_eq!(e4.len(), 1, "expected only ci_wf_fuzz_check, got: {e4:?}");
        assert!(e4[0].contains("ci_wf_fuzz_check"));
    }

    #[test]
    fn aggregate_scoping_and_guard_deletion_negatives() {
        let cfg = load_live_lanes();
        let live = fs::read_to_string(repo_root().join(".github/workflows/ci.yml")).expect("live ci.yml");

        // (a) Isolated missing `needs.lane.result` while `needs.plan_lint.result`
        // remain present: fails with ONLY `ci_wf_aggregate_needs_result`.
        // Guard-deletion proof: deleting `!agg_sec.contains("needs.lane.result")` lets this pass.
        let no_lane_res = live.replace("needs.lane.result", "needs.other.result");
        assert_ne!(no_lane_res, live);
        assert!(no_lane_res.contains("needs.plan_lint.result"));
        let ea = validate_workflow_yaml(&no_lane_res, &cfg, "missing_lane_result_only.yml");
        assert_eq!(ea.len(), 1, "(a) expected only ci_wf_aggregate_needs_result, got: {ea:?}");
        assert!(ea[0].contains("ci_wf_aggregate_needs_result"));
        assert_no_product_refusal(&ea);

        // (b1) `needs.*.result` placed ONLY in a sibling job AFTER `aggregate:` (`plan_lint:`):
        // fails with ONLY `ci_wf_aggregate_needs_result`.
        // Guard-deletion proof: removing `agg_end` (`&clean[agg_start..]`) or the whole slice
        // (`&clean`) lets this pass.
        let agg_without_res = live
            .replace("needs.lane.result", "needs.other_lane.result")
            .replace("needs.plan_lint.result", "needs.other_pl.result");
        let sibling_after = agg_without_res.replacen(
            "          python3 --version",
            "          python3 --version\n          echo \"${{ needs.lane.result }} ${{ needs.plan_lint.result }} 'success'\"",
            1,
        );
        assert_ne!(sibling_after, agg_without_res);
        let eb1 = validate_workflow_yaml(&sibling_after, &cfg, "sibling_after_needs_result.yml");
        assert_eq!(eb1.len(), 1, "(b1) expected only ci_wf_aggregate_needs_result, got: {eb1:?}");
        assert!(eb1[0].contains("ci_wf_aggregate_needs_result"));
        assert_no_product_refusal(&eb1);

        // (b2) `needs.*.result` placed ONLY in a sibling job BEFORE `aggregate:` (`lane:`):
        // fails with ONLY `ci_wf_aggregate_needs_result`.
        // Guard-deletion proof: removing `agg_start` (`&clean[..agg_end]`) or the whole slice
        // (`&clean`) lets this pass.
        let sibling_before = agg_without_res.replacen(
            "          echo \"rustc: ${rustc_ver}\"",
            "          echo \"rustc: ${rustc_ver}\"\n          echo \"${{ needs.lane.result }} ${{ needs.plan_lint.result }} 'success'\"",
            1,
        );
        assert_ne!(sibling_before, agg_without_res);
        let eb2 = validate_workflow_yaml(&sibling_before, &cfg, "sibling_before_needs_result.yml");
        assert_eq!(eb2.len(), 1, "(b2) expected only ci_wf_aggregate_needs_result, got: {eb2:?}");
        assert!(eb2[0].contains("ci_wf_aggregate_needs_result"));
        assert_no_product_refusal(&eb2);

        // (c) Bad `needs` AND missing `needs.lane.result` together: MUST emit BOTH
        // `ci_wf_aggregate_job` AND `ci_wf_aggregate_needs_result`.
        // Guard-deletion proof: gating `ci_wf_aggregate_needs_result` on `has_lane && has_plan_lint`
        // (or on `clean.find("needs: [lane]")`) suppresses the second error and fails this test.
        let bad_needs_and_no_res = live
            .replacen("needs: [lane, plan_lint]", "needs: [lane]", 1)
            .replace("needs.lane.result", "needs.other.result");
        let ec = validate_workflow_yaml(&bad_needs_and_no_res, &cfg, "bad_needs_and_missing_res.yml");
        assert_eq!(ec.len(), 2, "(c) expected both aggregate job and result errors, got: {ec:?}");
        assert!(ec.iter().any(|e| e.contains("ci_wf_aggregate_job")));
        assert!(ec.iter().any(|e| e.contains("ci_wf_aggregate_needs_result")));
        assert_no_product_refusal(&ec);

        // (d) Nested `aggregate:` decoy inside `lane:` step (indent 10) while real direct-child
        // `aggregate:` (indent 2) omits `plan_lint` from `needs:`: fails with ONLY `ci_wf_aggregate_job`.
        // Guard-deletion proof: dropping `indent == direct_job_indent` hijacks onto the decoy
        // inside `lane:` (which carries both `needs: [lane, plan_lint]` and `needs.*.result`)
        // and returns 0 errors.
        let nested_agg_hijack = live
            .replacen("\n    needs: [lane, plan_lint]\n", "\n    needs: [lane]\n", 1)
            .replacen(
                "          echo \"rustc: ${rustc_ver}\"",
                "          echo \"rustc: ${rustc_ver}\"\n          aggregate:\n            needs: [lane, plan_lint]\n            run: test \"${{ needs.lane.result }}\" = 'success' && test \"${{ needs.plan_lint.result }}\" = 'success'",
                1,
            );
        assert_ne!(nested_agg_hijack, live);
        let ed = validate_workflow_yaml(&nested_agg_hijack, &cfg, "nested_aggregate_hijack.yml");
        assert_eq!(ed.len(), 1, "(d) expected only ci_wf_aggregate_job, got: {ed:?}");
        assert!(ed[0].contains("ci_wf_aggregate_job"));
        assert_no_product_refusal(&ed);

        // (e) Nested `needs: [lane, plan_lint]` decoy inside `aggregate.steps[*].run` (indent 10)
        // while direct job-level `needs:` (indent 4) is absent: fails with ONLY `ci_wf_aggregate_job`.
        // Guard-deletion proof: dropping `indent == direct_prop_indent` (reverting to `indent > agg_indent`)
        // accepts the decoy inside `steps:` and returns 0 errors.
        let nested_needs_hijack = live
            .replacen("    needs: [lane, plan_lint]\n", "", 1)
            .replacen(
                "          cargo run --locked -p xtask -- check-ci \\",
                "          needs: [lane, plan_lint]\n          cargo run --locked -p xtask -- check-ci \\",
                1,
            );
        assert_ne!(nested_needs_hijack, live);
        let ee = validate_workflow_yaml(&nested_needs_hijack, &cfg, "nested_needs_hijack.yml");
        assert_eq!(ee.len(), 1, "(e) expected only ci_wf_aggregate_job, got: {ee:?}");
        assert!(ee[0].contains("ci_wf_aggregate_job"));
        assert_no_product_refusal(&ee);
    }
}
