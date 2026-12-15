#![forbid(unsafe_code)]

//! `xtask check-sources` (`BD-049`, `GATE-DATA-01`):
//! Std-only verifier for `registries/sources.toml` (§46 `SourceCard` + `AccessTerms`).
//! Enforces schema, link integrity, 64-hex SHA-256 digests, robots rule syntax,
//! access-class vs key-requirement cross-checks, grant scope/permission containment,
//! zero orphan `[[access_terms]]` rows, and optional 90-day reading freshness audit.
//! The file check also requires the M0 dataset and identity scopes. Passing these
//! structural checks does not establish live policy evidence or full §46 coverage.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::json::Json;
use crate::toml_lite::{self, Value};

#[derive(Debug, Clone)]
pub struct SourceCheckReport {
    pub registry_path: String,
    pub epoch: i64,
    pub source_count: usize,
    pub access_terms_count: usize,
    pub valid_terms_count: usize,
    pub fail_closed_count: usize,
    pub owner_gated_keys: Vec<String>,
    pub stale_keys: Vec<String>,
    pub failures: Vec<String>,
}

impl SourceCheckReport {
    pub fn ok(&self) -> bool {
        self.failures.is_empty()
    }

    pub fn to_json(&self) -> Json {
        let mut m = BTreeMap::new();
        m.insert("ok".into(), Json::Bool(self.ok()));
        m.insert("registry_path".into(), Json::Str(self.registry_path.clone()));
        m.insert("epoch".into(), Json::Number(self.epoch.to_string()));
        m.insert("source_count".into(), Json::Number(self.source_count.to_string()));
        m.insert("access_terms_count".into(), Json::Number(self.access_terms_count.to_string()));
        m.insert("valid_terms_count".into(), Json::Number(self.valid_terms_count.to_string()));
        m.insert("fail_closed_count".into(), Json::Number(self.fail_closed_count.to_string()));
        m.insert(
            "owner_gated_keys".into(),
            Json::Array(self.owner_gated_keys.iter().cloned().map(Json::Str).collect()),
        );
        m.insert(
            "stale_keys".into(),
            Json::Array(self.stale_keys.iter().cloned().map(Json::Str).collect()),
        );
        m.insert(
            "failures".into(),
            Json::Array(self.failures.iter().cloned().map(Json::Str).collect()),
        );
        Json::Object(m)
    }
}

pub fn run(args: &[String]) -> ExitCode {
    let mut root = PathBuf::from(".");
    let mut registry_rel = PathBuf::from("registries/sources.toml");
    let mut as_of: Option<String> = None;
    let mut json_mode = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--root" if i + 1 < args.len() => {
                root = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--registry" if i + 1 < args.len() => {
                registry_rel = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--as-of" if i + 1 < args.len() => {
                as_of = Some(args[i + 1].clone());
                i += 2;
            }
            "--json" => {
                json_mode = true;
                i += 1;
            }
            "--help" | "-h" => {
                eprintln!(
                    "Usage: xtask check-sources [--root <dir>] [--registry <path>] [--as-of <YYYY-MM-DD>] [--json]"
                );
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("check-sources: unknown or incomplete option `{other}`");
                return ExitCode::from(2);
            }
        }
    }

    if let Some(ref d) = as_of
        && parse_iso_days(d).is_none()
    {
        eprintln!("check-sources: invalid --as-of YYYY-MM-DD `{d}`");
        return ExitCode::from(2);
    }

    let reg_path = if registry_rel.is_absolute() {
        registry_rel
    } else {
        root.join(&registry_rel)
    };
    let report = match verify_sources_file(&reg_path, as_of.as_deref()) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("check-sources: {e}");
            return ExitCode::from(2);
        }
    };

    if json_mode {
        println!("{}", report.to_json().to_canonical_json());
    } else if report.ok() {
        println!(
            "check-sources: OK (sources={}, terms={}, valid={}, fail_closed={}, stale={})",
            report.source_count,
            report.access_terms_count,
            report.valid_terms_count,
            report.fail_closed_count,
            report.stale_keys.len()
        );
    } else {
        eprintln!(
            "check-sources: FAILED ({} failure(s) across {} sources)",
            report.failures.len(),
            report.source_count
        );
        for f in &report.failures {
            eprintln!("  - {f}");
        }
    }

    if report.ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

pub fn verify_sources_file(
    reg_path: &Path,
    as_of: Option<&str>,
) -> Result<SourceCheckReport, String> {
    let text = fs::read_to_string(reg_path)
        .map_err(|e| format!("failed to read {}: {e}", reg_path.display()))?;
    verify_sources(&reg_path.display().to_string(), &text, as_of, true)
}

// Independent of the rows being checked. A deleted card and its matching
// terms leave no broken reference, and two siblings can exchange valid IDs.
const FERC_DATASETS: &[(u8, &str)] = &[
    (0, "ferc.552"), (1, "ferc.552"), (26, "crosswalk.cid"), (27, "ferc.nepa"),
    (28, "ferc.549d"), (29, "ferc.549d"), (34, "ferc.549b"), (42, "ferc.form1"),
    (43, "ferc.form1"), (44, "ferc.form1"), (45, "ferc.page700"), (46, "ferc.form1"),
];
const IDENTITY_INPUTS: &[(&str, &str)] = &[
    ("phmsa.files.opid_list", "crosswalk.opid"),
    ("phmsa.files.npms_county_mileage", "crosswalk.county"),
    ("eia.files.ngqs_176", "crosswalk.eia176"),
];

#[derive(Debug, Clone)]
struct ParsedTerms {
    scope: String,
    method: String,
    automated_access: String,
    key_requirement: String,
    robots_fetched_days: Option<i64>,
    owner_ruling_refs: Vec<String>,
    valid: bool,
}

fn verify_sources(
    label: &str,
    toml_text: &str,
    as_of: Option<&str>,
    require_m0: bool,
) -> Result<SourceCheckReport, String> {
    let doc = toml_lite::parse(toml_text)?;
    let mut failures = Vec::new();
    let as_of_days = match as_of {
        Some(d) => match parse_iso_days(d) {
            Some(v) => Some(v),
            None => return Err(format!("invalid --as-of YYYY-MM-DD `{d}`")),
        },
        None => None,
    };

    if doc.root.get("registry").and_then(Value::as_str) != Some("source_schema") {
        failures.push("header `registry` must equal \"source_schema\"".into());
    }
    if doc.root.get("schema_version").and_then(Value::as_i64) != Some(1) {
        failures.push("header `schema_version` must equal 1".into());
    }
    let epoch = doc.root.get("epoch").and_then(Value::as_i64).unwrap_or(0);
    if epoch < 1 {
        failures.push("header `epoch` must be >= 1".into());
    }

    let raw_terms = doc
        .root
        .get("access_terms")
        .and_then(Value::as_array)
        .unwrap_or(&[]);
    let raw_sources = doc
        .root
        .get("sources")
        .and_then(Value::as_array)
        .unwrap_or(&[]);
    if raw_sources.is_empty() {
        failures.push("registries/sources.toml declares zero [[sources]] rows".into());
    }

    let mut terms_map: BTreeMap<String, ParsedTerms> = BTreeMap::new();
    let mut valid_terms_count = 0usize;
    let mut fail_closed_count = 0usize;
    let pending = crate::hash::sha256::hex_digest(include_bytes!(
        "../../data/fixtures/bd-049/pending_live_terms_notice.txt"
    ));

    for (idx, item) in raw_terms.iter().enumerate() {
        let Some(tbl) = item.as_table() else {
            failures.push(format!("access_terms[{idx}] is not a table"));
            continue;
        };
        let Some(id) = tbl.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()) else {
            failures.push(format!("access_terms[{idx}] missing id"));
            continue;
        };
        if terms_map.contains_key(id) {
            failures.push(format!("duplicate access_terms id `{id}`"));
            continue;
        }
        let licence_class = tbl.get("licence_class").and_then(Value::as_str).unwrap_or("");
        if !matches!(licence_class, "L0" | "L1" | "L2" | "L3" | "L4") {
            failures.push(format!("access_terms `{id}` invalid licence_class `{licence_class}`"));
        }
        let scope = tbl.get("artifact_scope").and_then(Value::as_str).unwrap_or("");
        if !is_valid_scope(scope) {
            failures.push(format!("access_terms `{id}` invalid artifact_scope `{scope}`"));
        }
        if tbl.get("rights_holder").and_then(Value::as_str).is_none_or(str::is_empty) {
            failures.push(format!("access_terms `{id}` missing rights_holder"));
        }
        let lic_sha = tbl.get("licence_sha256").and_then(Value::as_str).unwrap_or("");
        if !is_hex64(lic_sha) {
            failures.push(format!("access_terms `{id}` invalid 64-hex licence_sha256"));
        }
        let terms_url = tbl.get("terms_url").and_then(Value::as_str).unwrap_or("");
        if !is_http_url(terms_url) {
            failures.push(format!("access_terms `{id}` invalid terms_url `{terms_url}`"));
        }
        let terms_sha = tbl.get("terms_sha256").and_then(Value::as_str).unwrap_or("");
        if !is_hex64(terms_sha) {
            failures.push(format!("access_terms `{id}` invalid 64-hex terms_sha256"));
        }
        let access_method = tbl.get("access_method").and_then(Value::as_str).unwrap_or("");
        if !matches!(
            access_method,
            "http_get" | "public_download" | "manual_import" | "authenticated_api"
        ) {
            failures.push(format!("access_terms `{id}` invalid access_method `{access_method}`"));
        }
        let automated_access = tbl.get("automated_access").and_then(Value::as_str).unwrap_or("");
        if !matches!(automated_access, "permitted" | "silent" | "prohibited" | "unknown") {
            failures.push(format!(
                "access_terms `{id}` invalid automated_access `{automated_access}`"
            ));
        }
        let key_req = tbl.get("key_requirement").and_then(Value::as_str).unwrap_or("");
        if !matches!(key_req, "none" | "optional" | "required") {
            failures.push(format!("access_terms `{id}` invalid key_requirement `{key_req}`"));
        }
        if access_method == "authenticated_api" && key_req != "required" {
            failures.push(format!(
                "access_terms `{id}` uses authenticated_api without key_requirement = \"required\""
            ));
        }

        let mut robots_fetched_days = None;
        let mut pending_capture = lic_sha == pending || terms_sha == pending;
        match tbl.get("robots").and_then(Value::as_table) {
            Some(rob) => {
                let fetched_at = rob.get("fetched_at").and_then(Value::as_str).unwrap_or("");
                match parse_utc_instant_days(fetched_at) {
                    Some(d) => robots_fetched_days = Some(d),
                    None => failures.push(format!(
                        "access_terms `{id}` invalid robots.fetched_at `{fetched_at}`"
                    )),
                }
                let rsha = rob.get("sha256").and_then(Value::as_str).unwrap_or("");
                pending_capture |= rsha == pending;
                if !is_hex64(rsha) {
                    failures.push(format!("access_terms `{id}` invalid robots.sha256"));
                }
                if rob.get("agent").and_then(Value::as_str).is_none_or(str::is_empty) {
                    failures.push(format!("access_terms `{id}` missing robots.agent"));
                }
                match rob.get("disallow").and_then(Value::as_array) {
                    Some(rules) => {
                        for rule in rules {
                            let s = rule.as_str().unwrap_or("");
                            if (!(s.starts_with('/') || s == "*"))
                                || s.chars().any(char::is_whitespace)
                            {
                                failures.push(format!(
                                    "access_terms `{id}` invalid robots.disallow rule `{s}`"
                                ));
                            }
                        }
                    }
                    None => failures.push(format!("access_terms `{id}` missing robots.disallow array")),
                }
            }
            None => failures.push(format!("access_terms `{id}` missing robots table")),
        }

        let perm_refs = collect_str_array(tbl, "permission_refs", id, &mut failures);
        let owner_refs = collect_str_array(tbl, "owner_ruling_refs", id, &mut failures);

        match tbl.get("grants").and_then(Value::as_array) {
            Some(grants) => {
                for (gidx, gval) in grants.iter().enumerate() {
                    let Some(gtbl) = gval.as_table() else {
                        failures.push(format!("access_terms `{id}` grants[{gidx}] not a table"));
                        continue;
                    };
                    let op = gtbl.get("operation").and_then(Value::as_str).unwrap_or("");
                    if !matches!(op, "fetch" | "parse" | "retain" | "derive" | "redistribute" | "train") {
                        failures.push(format!("access_terms `{id}` grants[{gidx}] invalid operation `{op}`"));
                    }
                    if op == "fetch"
                        && (automated_access == "prohibited" || access_method == "manual_import")
                    {
                        failures.push(format!(
                            "access_terms `{id}` grants[{gidx}] automated fetch contradicts access restrictions"
                        ));
                    }
                    let gscope = gtbl.get("scope").and_then(Value::as_str).unwrap_or("");
                    if !is_valid_scope(gscope)
                        || (gscope != scope && !gscope.starts_with(&format!("{scope}/")))
                    {
                        failures.push(format!(
                            "access_terms `{id}` grants[{gidx}] scope `{gscope}` exceeds `{scope}`"
                        ));
                    }
                    let exp = gtbl.get("expires_at").and_then(Value::as_str).unwrap_or("");
                    if parse_utc_instant_days(exp).is_none() {
                        failures.push(format!(
                            "access_terms `{id}` grants[{gidx}] invalid expires_at `{exp}`"
                        ));
                    }
                    let pref = gtbl.get("permission_ref").and_then(Value::as_str).unwrap_or("");
                    if !perm_refs.iter().any(|p| p == pref) && !owner_refs.iter().any(|p| p == pref) {
                        failures.push(format!(
                            "access_terms `{id}` grants[{gidx}] permission_ref `{pref}` unresolved"
                        ));
                    }
                    let _ = collect_str_array(gtbl, "conditions", id, &mut failures);
                }
            }
            None => failures.push(format!("access_terms `{id}` missing grants array")),
        }

        let valid = match tbl.get("valid").and_then(Value::as_bool) {
            Some(b) => b,
            None => {
                failures.push(format!("access_terms `{id}` missing boolean `valid`"));
                false
            }
        };
        if pending_capture && (valid || tbl.get("grants").and_then(Value::as_array).is_some_and(|g| !g.is_empty())) {
            failures.push(format!("access_terms `{id}` cannot validate or grant rights from a pending notice"));
        }
        if valid {
            valid_terms_count += 1;
        } else {
            fail_closed_count += 1;
        }

        terms_map.insert(
            id.to_owned(),
            ParsedTerms {
                scope: scope.to_owned(),
                method: access_method.to_owned(),
                automated_access: automated_access.to_owned(),
                key_requirement: key_req.to_owned(),
                robots_fetched_days,
                owner_ruling_refs: owner_refs,
                valid,
            },
        );
    }

    let mut seen_keys = BTreeSet::new();
    let mut used_terms = BTreeSet::new();
    let mut owner_gated_keys = Vec::new();
    let mut stale_keys = Vec::new();

    for (idx, item) in raw_sources.iter().enumerate() {
        let Some(tbl) = item.as_table() else {
            failures.push(format!("sources[{idx}] is not a table"));
            continue;
        };
        let Some(key) = tbl
            .get("source_key")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty() && !s.chars().any(char::is_whitespace))
        else {
            failures.push(format!("sources[{idx}] missing or whitespace-bearing source_key"));
            continue;
        };
        if !seen_keys.insert(key.to_owned()) {
            failures.push(format!("duplicate source_key `{key}`"));
            continue;
        }
        for req in ["publisher", "content", "granularity", "format", "tag"] {
            if tbl.get(req).and_then(Value::as_str).is_none_or(str::is_empty) {
                failures.push(format!("source `{key}` missing `{req}`"));
            }
        }
        let url_tpl = tbl.get("url_template").and_then(Value::as_str).unwrap_or("");
        if !is_http_url(url_tpl) {
            failures.push(format!("source `{key}` invalid url_template `{url_tpl}`"));
        }
        match tbl.get("latency").and_then(Value::as_table) {
            Some(lat) => {
                if lat.get("expected_seconds").and_then(Value::as_i64).is_none_or(|n| n < 0)
                    || lat.get("tolerance_seconds").and_then(Value::as_i64).is_none_or(|n| n < 0)
                {
                    failures.push(format!("source `{key}` invalid latency seconds"));
                }
            }
            None => failures.push(format!("source `{key}` missing latency table")),
        }
        let access = tbl.get("access").and_then(Value::as_str).unwrap_or("");
        if !matches!(access, "public_keyless" | "keyed" | "private" | "walled") {
            failures.push(format!("source `{key}` invalid access `{access}`"));
        }
        let last_ver = tbl.get("last_verified").and_then(Value::as_str).unwrap_or("");
        let last_ver_days = parse_iso_days(last_ver);
        if last_ver_days.is_none() {
            failures.push(format!("source `{key}` invalid last_verified `{last_ver}`"));
        }
        let parsers = collect_str_array(tbl, "parser_ids", key, &mut failures);
        if parsers.is_empty() {
            failures.push(format!("source `{key}` declares empty parser_ids"));
        }
        let feeds = collect_str_array(tbl, "feeds", key, &mut failures);

        let terms_id = tbl.get("access_terms").and_then(Value::as_str).unwrap_or("");
        match terms_map.get(terms_id) {
            Some(t) => {
                used_terms.insert(terms_id.to_owned());
                if let Some(dataset) = key.strip_prefix("ferc.data_api.")
                    && let Some((_, feed)) = FERC_DATASETS.iter().find(|(id, _)| id.to_string() == dataset)
                    && (url_tpl != format!("https://api.data.ferc.gov/v1/dataset/{dataset}/details")
                        || t.scope != key.replace('.', "/") || t.method != "authenticated_api"
                        || access != "keyed" || t.key_requirement != "required"
                        || !t.owner_ruling_refs.iter().any(|r| r == "OPEN-008")
                        || !feeds.iter().any(|f| f == *feed)
                        || !parsers.iter().any(|p| p == "ferc_data_api"))
                {
                    failures.push(format!("source `{key}` must bind its own FERC dataset, feed and keyed policy"));
                }
                if let Some((_, feed)) = IDENTITY_INPUTS.iter().find(|(source, _)| *source == key) {
                    let method_ok = if key == "phmsa.files.opid_list" {
                        t.method == "manual_import" && t.automated_access == "prohibited"
                    } else {
                        matches!(t.method.as_str(), "public_download" | "http_get")
                    };
                    if !method_ok || t.scope != key.replace('.', "/") || access != "public_keyless"
                        || t.key_requirement != "none" || !feeds.iter().any(|f| f == *feed)
                        || !feeds.iter().any(|f| f == "crosswalk.identity")
                        || !parsers.iter().any(|p| p == "fpline.identity-sources")
                    {
                        failures.push(format!("source `{key}` has inconsistent identity input scope, parser or access"));
                    }
                }
                if access == "public_keyless" && t.key_requirement == "required" {
                    failures.push(format!(
                        "source `{key}` is public_keyless but `{terms_id}` has key_requirement = \"required\""
                    ));
                }
                if access == "keyed" && t.key_requirement == "none" {
                    failures.push(format!(
                        "source `{key}` is keyed but `{terms_id}` has key_requirement = \"none\""
                    ));
                }
                if t.owner_ruling_refs.iter().any(|r| r == "OPEN-011") && access == "keyed" {
                    failures.push(format!("source `{key}` cannot use OPEN-011 (Part 358) as a data key ruling"));
                }
                if t.owner_ruling_refs.iter().any(|r| r == "OPEN-010" || r == "OPEN-008") {
                    owner_gated_keys.push(key.to_owned());
                }
                if let Some(today) = as_of_days {
                    let lv_future = last_ver_days.is_some_and(|d| d > today);
                    let rob_future = t.robots_fetched_days.is_some_and(|d| d > today);
                    if t.valid && (lv_future || rob_future) {
                        failures.push(format!(
                            "source `{key}` has valid=true with future-dated last_verified or robots.fetched_at"
                        ));
                    }
                    let lv_stale = last_ver_days.is_some_and(|d| today - d > 90);
                    let rob_stale = t.robots_fetched_days.is_some_and(|d| today - d > 90);
                    if t.valid && (lv_stale || rob_stale) {
                        stale_keys.push(key.to_owned());
                        failures.push(format!(
                            "source `{key}` has valid=true with terms/robots reading older than 90 days"
                        ));
                    } else if lv_stale || rob_stale {
                        stale_keys.push(key.to_owned());
                    }
                }
            }
            None => failures.push(format!(
                "source `{key}` references unknown access_terms `{terms_id}`"
            )),
        }
    }

    if require_m0 {
        for key in FERC_DATASETS.iter().map(|(id, _)| format!("ferc.data_api.{id}"))
            .chain(IDENTITY_INPUTS.iter().map(|(key, _)| (*key).to_owned()))
        {
            if !seen_keys.contains(&key) {
                failures.push(format!("missing M0 source `{key}`"));
            }
        }
    }
    for tid in terms_map.keys() {
        if !used_terms.contains(tid) {
            failures.push(format!("orphan access_terms `{tid}` not referenced by any [[sources]] row"));
        }
    }

    Ok(SourceCheckReport {
        registry_path: label.to_owned(),
        epoch,
        source_count: seen_keys.len(),
        access_terms_count: terms_map.len(),
        valid_terms_count,
        fail_closed_count,
        owner_gated_keys,
        stale_keys,
        failures,
    })
}

fn collect_str_array(
    tbl: &BTreeMap<String, Value>,
    field: &str,
    owner: &str,
    failures: &mut Vec<String>,
) -> Vec<String> {
    match tbl.get(field).and_then(Value::as_array) {
        Some(arr) => {
            let mut out = Vec::with_capacity(arr.len());
            for v in arr {
                match v.as_str() {
                    Some(s) if !s.is_empty() => out.push(s.to_owned()),
                    _ => failures.push(format!("`{owner}`.{field} contains non-string or empty entry")),
                }
            }
            out
        }
        None => {
            failures.push(format!("`{owner}` missing string array `{field}`"));
            Vec::new()
        }
    }
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_http_url(s: &str) -> bool {
    let rest = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"));
    rest.is_some_and(|r| !r.is_empty() && !r.starts_with('/') && !r.chars().any(char::is_whitespace))
}

fn is_valid_scope(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 1024
        && !s.split('/').any(|p| {
            p.is_empty()
                || matches!(p, "." | "..")
                || !p.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        })
}

fn parse_utc_instant_days(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() != 20 || b[10] != b'T' || b[13] != b':' || b[16] != b':' || b[19] != b'Z' {
        return None;
    }
    let days = parse_iso_days(&s[..10])?;
    let h: u32 = s[11..13].parse().ok()?;
    let m: u32 = s[14..16].parse().ok()?;
    let sec: u32 = s[17..19].parse().ok()?;
    if h <= 23 && m <= 59 && sec <= 59 {
        Some(days)
    } else {
        None
    }
}

fn parse_iso_days(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let y: i64 = s[0..4].parse().ok()?;
    let m: i64 = s[5..7].parse().ok()?;
    let d: i64 = s[8..10].parse().ok()?;
    if !(1900..=2200).contains(&y) || !(1..=12).contains(&m) || d < 1 {
        return None;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0);
    let max_d = match m {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if d > max_d {
        return None;
    }
    // Howard Hinnant civil-from-days inverse (days since 1970-01-01).
    let y_adj = y - i64::from(m <= 2);
    let era = y_adj.div_euclid(400);
    let yoe = y_adj - era * 400;
    let mp = m + if m > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root")
            .to_path_buf()
    }

    #[test]
    fn check_sources_live_repo_passes_with_honest_fail_closed_posture() {
        let reg_path = repo_root().join("registries/sources.toml");
        let rep = verify_sources_file(&reg_path, Some("2026-12-05")).expect("verify sources.toml");
        assert!(rep.ok(), "unexpected failures: {:?}", rep.failures);
        // Original 18 plus 12 separately scoped FERC datasets and three identity inputs.
        assert_eq!(rep.source_count, 33);
        assert_eq!(rep.access_terms_count, 33);
        assert_eq!(rep.valid_terms_count, 0);
        assert_eq!(rep.fail_closed_count, 33);
        for dataset in [0, 1, 26, 27, 28, 29, 34, 42, 43, 44, 45, 46] {
            assert!(rep.owner_gated_keys.contains(&format!("ferc.data_api.{dataset}")));
        }
        assert!(rep.owner_gated_keys.iter().any(|k| k == "ebb.alliance"));
        assert!(rep.owner_gated_keys.iter().any(|k| k == "ferc.data_api"));
        assert!(rep.stale_keys.is_empty());
    }

    #[test]
    fn m0_requires_scoped_datasets_even_when_all_terms_links_resolve() {
        let catalog = include_str!("../../registries/sources.toml");
        let start = catalog.find("[[sources]]\nsource_key = \"ferc.data_api.1\"").unwrap();
        let end = start + 1 + catalog[start + 1..].find("[[sources]]").unwrap();
        let missing = [&catalog[..start], &catalog[end..]].concat();
        let zero = "access_terms = \"TERMS-ferc-data_api-0\"";
        let one = "access_terms = \"TERMS-ferc-data_api-1\"";
        let swapped = catalog.replace(zero, "SWAP").replace(one, zero).replace("SWAP", one);
        for (text, reason) in [
            (missing, "missing M0 source `ferc.data_api.1`"),
            (swapped, "source `ferc.data_api.0` must bind"),
            (catalog.replacen("/dataset/45/details", "/dataset/34/details", 1), "source `ferc.data_api.45` must bind"),
            (catalog.replace("manual_import", "public_download"), "source `phmsa.files.opid_list` has inconsistent"),
            (catalog.replace("OPEN-008", "OPEN-011"), "cannot use OPEN-011"),
            (catalog.replacen("\nvalid = false\n", "\nvalid = true\n", 1), "cannot validate or grant rights"),
        ] {
            let report = verify_sources("mem", &text, None, true).unwrap();
            assert!(report.failures.iter().any(|msg| msg.contains(reason)), "{reason}: {:?}", report.failures);
            assert!(!report.failures.iter().any(|msg| msg.contains("orphan") || msg.contains("unknown access_terms")));
        }
    }

    #[test]
    fn check_sources_rejects_broken_links_contradictory_access_orphans_and_stale_valid() {
        let verify_sources_str = |label: &str, text: &str, day: Option<&str>| verify_sources(label, text, day, false);
        let valid_sha = crate::hash::sha256::hex_digest(b"synthetic test policy");
        let base = |access: &str, method: &str, key_req: &str, valid: bool, extra_terms: &str| {
            format!(
                "registry = \"source_schema\"\nschema_version = 1\nepoch = 1\n\n\
                 [[sources]]\nsource_key = \"test.src\"\npublisher = \"Test\"\n\
                 url_template = \"https://example.org/data\"\ncontent = \"data\"\n\
                 granularity = \"daily\"\nlatency = {{ expected_seconds = 60, tolerance_seconds = 10 }}\n\
                 format = \"csv\"\naccess = \"{access}\"\nfeeds = [\"f1\"]\ntag = \"m0\"\n\
                 last_verified = \"2026-01-01\"\naccess_terms = \"TERMS-test\"\nparser_ids = [\"p1\"]\n\n\
                 [[access_terms]]\nid = \"TERMS-test\"\nlicence_class = \"L0\"\nartifact_scope = \"test/src\"\n\
                 rights_holder = \"Test\"\nlicence_sha256 = \"{valid_sha}\"\nattribution = \"Test\"\n\
                 robots = {{ fetched_at = \"2026-01-01T00:00:00Z\", sha256 = \"{valid_sha}\", agent = \"fpline-harvester\", disallow = [] }}\n\
                 terms_url = \"https://example.org/terms\"\nterms_sha256 = \"{valid_sha}\"\n\
                 access_method = \"{method}\"\nautomated_access = \"silent\"\nkey_requirement = \"{key_req}\"\n\
                 grants = []\npermission_refs = []\nowner_ruling_refs = []\nvalid = {valid}\n{extra_terms}"
            )
        };

        // 1. authenticated_api without key_requirement = required FAILS.
        let r1 = verify_sources_str("mem", &base("keyed", "authenticated_api", "optional", false, ""), None).unwrap();
        assert!(!r1.ok(), "authenticated_api without required key must fail");

        // 2. public_keyless with key_requirement = required FAILS.
        let r2 = verify_sources_str("mem", &base("public_keyless", "http_get", "required", false, ""), None).unwrap();
        assert!(!r2.ok(), "public_keyless with required key must fail");

        // 3. Orphan access_terms FAILS.
        let orphan = format!(
            "\n[[access_terms]]\nid = \"TERMS-orphan\"\nlicence_class = \"L0\"\nartifact_scope = \"test/o\"\n\
             rights_holder = \"Test\"\nlicence_sha256 = \"{valid_sha}\"\nattribution = \"Test\"\n\
             robots = {{ fetched_at = \"2026-01-01T00:00:00Z\", sha256 = \"{valid_sha}\", agent = \"fpline-harvester\", disallow = [] }}\n\
             terms_url = \"https://example.org/terms\"\nterms_sha256 = \"{valid_sha}\"\n\
             access_method = \"http_get\"\nautomated_access = \"silent\"\nkey_requirement = \"none\"\n\
             grants = []\npermission_refs = []\nowner_ruling_refs = []\nvalid = false\n"
        );
        let r3 = verify_sources_str("mem", &base("public_keyless", "http_get", "none", false, &orphan), None).unwrap();
        assert!(!r3.ok(), "orphan access_terms must fail");

        // 4. Stale (>90d) reading with valid=true FAILS; with valid=false records stale_keys cleanly.
        let r4_bad = verify_sources_str("mem", &base("public_keyless", "http_get", "none", true, ""), Some("2026-06-01")).unwrap();
        assert!(!r4_bad.ok(), "valid=true reading >90d old must fail");
        let r4_fc = verify_sources_str("mem", &base("public_keyless", "http_get", "none", false, ""), Some("2026-06-01")).unwrap();
        assert!(r4_fc.ok(), "valid=false fail-closed reading stays ok while reporting stale_keys");
        assert_eq!(r4_fc.stale_keys, vec!["test.src".to_owned()]);

        // 5. Future-dated reading with valid=true FAILS closed.
        let r5_fut = verify_sources_str("mem", &base("public_keyless", "http_get", "none", true, ""), Some("2025-12-01")).unwrap();
        assert!(!r5_fut.ok(), "valid=true reading dated in the future must fail closed");
    }
}
