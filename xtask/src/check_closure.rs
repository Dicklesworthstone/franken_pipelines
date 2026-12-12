#![forbid(unsafe_code)]

//! `xtask check-closure` (`BD-240`, `GATE-RB-05`, `BDF-056/066`, `PR2 B04`):
//! Std-only mechanical product-closure firewall over `.beads/issues.jsonl`.
//!
//! Proves that the Ratebase product-release receipt (`BD-240`) has zero direct
//! or transitive dependencies on:
//! - shadow executor / FA (`BD-090`, `BD-142`, `BD-056`),
//! - Stamp / WP-17 (`BD-091`, label `wp-17`),
//! - WP-18 / WP-19 / WP-20,
//! - EBB harvest (`wp-06`), or
//! - `frankensim` (by ref or label).
//!
//! Fails closed on missing root bead, malformed JSONL, dangling dependency IDs,
//! cycles inside the closure, or any prohibited direct/transitive dependency.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::json::{self, Json};

const DEFAULT_ROOT_BEAD: &str = "BD-240";

#[derive(Debug, Clone)]
pub struct BeadRow {
    pub id: String,
    pub external_ref: String,
    pub labels: Vec<String>,
    pub depends_on_ids: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ClosureAuditReport {
    pub issues_path: String,
    pub root_query: String,
    pub root_id: Option<String>,
    pub root_ref: Option<String>,
    pub total_beads_parsed: usize,
    pub closure_count_excluding_root: usize,
    pub forbidden_nodes: Vec<String>,
    pub dangling_deps: Vec<String>,
    pub cycles: Vec<String>,
    pub failures: Vec<String>,
}

impl ClosureAuditReport {
    pub fn ok(&self) -> bool {
        self.failures.is_empty()
            && self.forbidden_nodes.is_empty()
            && self.dangling_deps.is_empty()
            && self.cycles.is_empty()
            && self.root_id.is_some()
            && self.closure_count_excluding_root > 0
    }

    pub fn to_json(&self) -> Json {
        let mut m = BTreeMap::new();
        m.insert("ok".into(), Json::Bool(self.ok()));
        m.insert("issues_path".into(), Json::Str(self.issues_path.clone()));
        m.insert("root_query".into(), Json::Str(self.root_query.clone()));
        m.insert(
            "root_id".into(),
            self.root_id.as_deref().map_or(Json::Null, |s| Json::Str(s.to_owned())),
        );
        m.insert(
            "root_ref".into(),
            self.root_ref.as_deref().map_or(Json::Null, |s| Json::Str(s.to_owned())),
        );
        m.insert(
            "total_beads_parsed".into(),
            Json::Number(self.total_beads_parsed.to_string()),
        );
        m.insert(
            "closure_count_excluding_root".into(),
            Json::Number(self.closure_count_excluding_root.to_string()),
        );
        m.insert(
            "forbidden_nodes".into(),
            Json::Array(self.forbidden_nodes.iter().cloned().map(Json::Str).collect()),
        );
        m.insert(
            "dangling_deps".into(),
            Json::Array(self.dangling_deps.iter().cloned().map(Json::Str).collect()),
        );
        m.insert(
            "cycles".into(),
            Json::Array(self.cycles.iter().cloned().map(Json::Str).collect()),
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
    let mut issues_rel = PathBuf::from(".beads/issues.jsonl");
    let mut root_bead = DEFAULT_ROOT_BEAD.to_owned();
    let mut json_mode = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--root" if i + 1 < args.len() => {
                root = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--issues" if i + 1 < args.len() => {
                issues_rel = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--root-bead" if i + 1 < args.len() => {
                root_bead = args[i + 1].clone();
                i += 2;
            }
            "--json" => {
                json_mode = true;
                i += 1;
            }
            "--help" | "-h" => {
                eprintln!(
                    "Usage: xtask check-closure [--root <dir>] [--issues <path>] [--root-bead <BD-240>] [--json]"
                );
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("check-closure: unknown or incomplete option `{other}`");
                return ExitCode::from(2);
            }
        }
    }

    if root_bead.trim().is_empty() {
        eprintln!("check-closure: --root-bead must not be empty");
        return ExitCode::from(2);
    }

    let issues_path = if issues_rel.is_absolute() {
        issues_rel
    } else {
        root.join(&issues_rel)
    };

    let report = match audit_issues_file(&issues_path, root_bead.trim()) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("check-closure: {e}");
            return ExitCode::from(2);
        }
    };

    if json_mode {
        println!("{}", report.to_json().to_canonical_json());
    } else if report.ok() {
        println!(
            "check-closure OK: root={} ({}) closure={} forbidden=0 dangling=0 cycles=0",
            report.root_ref.as_deref().unwrap_or("?"),
            report.root_id.as_deref().unwrap_or("?"),
            report.closure_count_excluding_root,
        );
    } else {
        eprintln!(
            "check-closure FAILED: root={} forbidden={:?} dangling={:?} cycles={:?} failures={:?}",
            report.root_query,
            report.forbidden_nodes,
            report.dangling_deps,
            report.cycles,
            report.failures,
        );
    }

    if report.ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

pub fn audit_issues_file(path: &Path, root_bead: &str) -> Result<ClosureAuditReport, String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("failed to read `{}`: {e}", path.display()))?;
    Ok(audit_issues_jsonl(&path.display().to_string(), &raw, root_bead))
}

pub fn audit_issues_jsonl(issues_path: &str, raw: &str, root_bead: &str) -> ClosureAuditReport {
    let mut by_id: BTreeMap<String, BeadRow> = BTreeMap::new();
    let mut ref_to_id: BTreeMap<String, String> = BTreeMap::new();
    let mut failures = Vec::new();

    for (line_idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let val = match json::parse(trimmed) {
            Ok(v) => v,
            Err(e) => {
                failures.push(format!("line {}: malformed JSON: {e}", line_idx + 1));
                continue;
            }
        };
        let Some(id) = val.get("id").and_then(Json::as_str).map(str::trim).filter(|s| !s.is_empty()) else {
            failures.push(format!("line {}: missing non-empty `id`", line_idx + 1));
            continue;
        };
        let ext_ref = match val.get("external_ref") {
            None | Some(Json::Null) => id,
            Some(Json::Str(s)) if !s.is_empty() && s == s.trim() => s.as_str(),
            _ => {
                failures.push(format!("line {}: invalid external_ref", line_idx + 1));
                continue;
            }
        };
        let labels = match val.get("labels") {
            Some(Json::Array(arr)) if arr.iter().all(|v| {
                v.as_str().is_some_and(|s| !s.is_empty() && s == s.trim())
            }) => arr.iter().filter_map(Json::as_str).map(str::to_owned).collect(),
            _ => {
                failures.push(format!("line {}: expected an array of label strings", line_idx + 1));
                continue;
            }
        };
        let mut depends_on_ids = Vec::new();
        match val.get("dependencies") {
            None => {}
            Some(Json::Array(deps)) => {
                for dep in deps {
                    let target = dep.get("depends_on_id").and_then(Json::as_str);
                    if dep.get("issue_id").and_then(Json::as_str) != Some(id)
                        || !target.is_some_and(|s| !s.is_empty() && s == s.trim())
                    {
                        failures.push(format!("line {}: invalid dependency endpoints", line_idx + 1));
                        continue;
                    }
                    match dep.get("type").and_then(Json::as_str) {
                        Some("blocks" | "parent-child") => {
                            if let Some(target) = target {
                                depends_on_ids.push(target.to_owned());
                            }
                        }
                        Some("related" | "discovered-from") => {}
                        _ => failures.push(format!("line {}: unknown dependency type", line_idx + 1)),
                    }
                }
            }
            Some(_) => {
                failures.push(format!("line {}: `dependencies` must be an array", line_idx + 1));
                continue;
            }
        }
        if by_id.contains_key(id) {
            failures.push(format!("duplicate bead id `{id}` at line {}", line_idx + 1));
            continue;
        }
        if let Some(prev) = ref_to_id.insert(ext_ref.to_owned(), id.to_owned()) {
            failures.push(format!(
                "duplicate external_ref `{ext_ref}` for `{prev}` and `{id}` at line {}",
                line_idx + 1
            ));
            continue;
        }
        by_id.insert(
            id.to_owned(),
            BeadRow {
                id: id.to_owned(),
                external_ref: ext_ref.to_owned(),
                labels,
                depends_on_ids,
            },
        );
    }

    let root_id = if by_id.contains_key(root_bead) {
        Some(root_bead.to_owned())
    } else {
        ref_to_id.get(root_bead).cloned()
    };

    let Some(root_id_str) = root_id.clone() else {
        failures.push(format!("root bead `{root_bead}` not found in `{issues_path}`"));
        return ClosureAuditReport {
            issues_path: issues_path.to_owned(),
            root_query: root_bead.to_owned(),
            root_id: None,
            root_ref: None,
            total_beads_parsed: by_id.len(),
            closure_count_excluding_root: 0,
            forbidden_nodes: Vec::new(),
            dangling_deps: Vec::new(),
            cycles: Vec::new(),
            failures,
        };
    };

    let root_ref = by_id.get(&root_id_str).map(|r| r.external_ref.clone());
    let mut visited: BTreeSet<String> = BTreeSet::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    let mut dangling: BTreeSet<String> = BTreeSet::new();
    let mut forbidden: BTreeSet<String> = BTreeSet::new();

    if let Some(root_row) = by_id.get(&root_id_str) {
        if is_forbidden_row(root_row) {
            forbidden.insert(root_row.external_ref.clone());
        }
        for dep in &root_row.depends_on_ids {
            if dep == &root_id_str {
                continue;
            }
            if !by_id.contains_key(dep) {
                dangling.insert(format!("{} -> {}", root_row.external_ref, dep));
                if is_forbidden_ref(dep) {
                    forbidden.insert(dep.clone());
                }
            } else if visited.insert(dep.clone()) {
                queue.push_back(dep.clone());
            }
        }
    }

    while let Some(cur_id) = queue.pop_front() {
        let Some(row) = by_id.get(&cur_id) else {
            continue;
        };
        if is_forbidden_row(row) {
            forbidden.insert(row.external_ref.clone());
        }
        for dep in &row.depends_on_ids {
            if dep == &root_id_str {
                continue;
            }
            if !by_id.contains_key(dep) {
                dangling.insert(format!("{} -> {}", row.external_ref, dep));
                if is_forbidden_ref(dep) {
                    forbidden.insert(dep.clone());
                }
            } else if visited.insert(dep.clone()) {
                queue.push_back(dep.clone());
            }
        }
    }

    if visited.is_empty() {
        failures.push(format!("root bead `{root_bead}` has no resolved dependencies"));
    }
    // Cycle check across root + reachable closure using 3-color DFS.
    let mut color: BTreeMap<String, u8> = BTreeMap::new(); // 0=unvisited, 1=visiting, 2=done
    let mut cycles: BTreeSet<String> = BTreeSet::new();
    detect_cycles(&root_id_str, &by_id, &mut color, &mut cycles);

    ClosureAuditReport {
        issues_path: issues_path.to_owned(),
        root_query: root_bead.to_owned(),
        root_id,
        root_ref,
        total_beads_parsed: by_id.len(),
        closure_count_excluding_root: visited.len(),
        forbidden_nodes: forbidden.into_iter().collect(),
        dangling_deps: dangling.into_iter().collect(),
        cycles: cycles.into_iter().collect(),
        failures,
    }
}

fn detect_cycles(
    id: &str,
    by_id: &BTreeMap<String, BeadRow>,
    color: &mut BTreeMap<String, u8>,
    cycles: &mut BTreeSet<String>,
) {
    color.insert(id.to_owned(), 1);
    if let Some(row) = by_id.get(id) {
        for dep in &row.depends_on_ids {
            match color.get(dep).copied().unwrap_or(0) {
                1 => {
                    let dep_ref = by_id.get(dep).map_or(dep.as_str(), |r| r.external_ref.as_str());
                    cycles.insert(format!("{} -> {}", row.external_ref, dep_ref));
                }
                0 if by_id.contains_key(dep) => detect_cycles(dep, by_id, color, cycles),
                _ => {}
            }
        }
    }
    color.insert(id.to_owned(), 2);
}

fn is_forbidden_ref(r: &str) -> bool {
    let u = r.trim().to_ascii_uppercase();
    matches!(u.as_str(), "BD-090" | "BD-091" | "BD-142" | "BD-056")
        || u.starts_with("FPL-BD-090-")
        || u.starts_with("FPL-BD-091-")
        || u.starts_with("FPL-BD-142-")
        || u.starts_with("FPL-BD-056-")
        || u.contains("FRANKENSIM")
}

fn is_forbidden_row(row: &BeadRow) -> bool {
    if is_forbidden_ref(&row.external_ref) || is_forbidden_ref(&row.id) {
        return true;
    }
    row.labels.iter().any(|l| {
        let lower = l.to_ascii_lowercase();
        matches!(
            lower.as_str(),
            "wp-06" | "wp-17" | "wp-18" | "wp-19" | "wp-20" | "frankensim"
        ) || lower.contains("frankensim")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row_json(id: &str, ext: &str, labels: &[&str], deps: &[&str]) -> String {
        let lbls: Vec<String> = labels.iter().map(|s| format!("\"{s}\"")).collect();
        let dep_objs: Vec<String> = deps
            .iter()
            .map(|d| format!("{{\"issue_id\":\"{id}\",\"depends_on_id\":\"{d}\",\"type\":\"blocks\"}}"))
            .collect();
        format!(
            "{{\"id\":\"{id}\",\"external_ref\":\"{ext}\",\"labels\":[{}],\"dependencies\":[{}]}}",
            lbls.join(","),
            dep_objs.join(",")
        )
    }

    #[test]
    fn check_closure_accepts_clean_dag_and_rejects_prohibited_paths_and_faults() {
        // 1. Clean Ratebase closure with forbidden nodes sitting OUTSIDE BD-240's closure passes.
        let clean = [
            row_json("fpl-240", "BD-240", &["m0", "wp-30"], &["fpl-236", "fpl-049"]),
            row_json("fpl-236", "BD-236", &["m0", "wp-10"], &["fpl-076"]),
            row_json("fpl-076", "BD-076", &["m0", "wp-10"], &[]),
            row_json("fpl-049", "BD-049", &["m0", "wp-05"], &[]),
            row_json("fpl-090", "BD-090", &["m0", "wp-18"], &[]),
            row_json("fpl-091", "BD-091", &["m0", "wp-17"], &[]),
        ]
        .join("\n");
        let rep = audit_issues_jsonl("synthetic", &clean, "BD-240");
        assert!(rep.ok(), "{rep:?}");
        assert_eq!(rep.closure_count_excluding_root, 3);
        for bad in [
            row_json("fpl-240", "BD-240", &["wp-30"], &[]),
            clean.replacen("\"blocks\"", "\"blockz\"", 1),
            clean.replacen("\"issue_id\":\"fpl-240\"", "\"issue_id\":\"fpl-236\"", 1),
            clean.replacen("\"depends_on_id\":\"fpl-236\"", "\"depends_on_id\":null", 1),
            clean.replacen("\"wp-30\"", "null", 1),
        ] {
            let report = audit_issues_jsonl("malformed", &bad, "BD-240");
            assert!(!report.ok() && !report.failures.is_empty(), "{report:?}");
        }

        // 2. Direct BD-090 dependency fails.
        let with_090 = [
            row_json("fpl-240", "BD-240", &["m0", "wp-30"], &["fpl-090"]),
            row_json("fpl-090", "BD-090", &["m0", "wp-18"], &[]),
        ]
        .join("\n");
        let r090 = audit_issues_jsonl("synthetic", &with_090, "BD-240");
        assert!(!r090.ok());
        assert_eq!(r090.forbidden_nodes, vec!["BD-090"]);

        // 3. Transitive Stamp (BD-091 / wp-17) dependency fails.
        let with_stamp = [
            row_json("fpl-240", "BD-240", &["m0", "wp-30"], &["fpl-236"]),
            row_json("fpl-236", "BD-236", &["m0", "wp-10"], &["fpl-091"]),
            row_json("fpl-091", "BD-091", &["m0", "wp-17"], &[]),
        ]
        .join("\n");
        let rstamp = audit_issues_jsonl("synthetic", &with_stamp, "BD-240");
        assert!(!rstamp.ok());
        assert_eq!(rstamp.forbidden_nodes, vec!["BD-091"]);

        // 4. Transitive EBB (wp-06), BD-056, and frankensim labels fail.
        let with_ebb_fs = [
            row_json("fpl-240", "BD-240", &["m0", "wp-30"], &["fpl-067", "fpl-056", "fpl-sim"]),
            row_json("fpl-067", "BD-067", &["m0", "wp-06"], &[]),
            row_json("fpl-056", "BD-056", &["m0", "wp-05"], &[]),
            row_json("fpl-sim", "BD-999", &["m3", "frankensim-adapter"], &[]),
        ]
        .join("\n");
        let rebb = audit_issues_jsonl("synthetic", &with_ebb_fs, "BD-240");
        assert!(!rebb.ok());
        assert_eq!(rebb.forbidden_nodes, vec!["BD-056", "BD-067", "BD-999"]);

        // 5. Missing root, cycle, dangling dep, and malformed JSONL all fail closed.
        let missing = audit_issues_jsonl("synthetic", &clean, "BD-9999");
        assert!(!missing.ok());
        assert!(!missing.failures.is_empty());

        let cyc = [
            row_json("fpl-240", "BD-240", &["m0"], &["fpl-a"]),
            row_json("fpl-a", "BD-A", &["m0"], &["fpl-240"]),
        ]
        .join("\n");
        let rcyc = audit_issues_jsonl("synthetic", &cyc, "BD-240");
        assert!(!rcyc.ok());
        assert!(!rcyc.cycles.is_empty());

        let dangling = row_json("fpl-240", "BD-240", &["m0"], &["fpl-ghost"]);
        let rdang = audit_issues_jsonl("synthetic", &dangling, "BD-240");
        assert!(!rdang.ok());
        assert!(!rdang.dangling_deps.is_empty());

        let malformed = format!("{clean}\n{{not-valid-json");
        let rmal = audit_issues_jsonl("synthetic", &malformed, "BD-240");
        assert!(!rmal.ok());
        assert!(!rmal.failures.is_empty());

        // Pass 8A: corrupted non-array dependencies/labels fail closed, and lowercase/internal forbidden refs caught.
        let bad_deps = "{\"id\":\"fpl-240\",\"external_ref\":\"BD-240\",\"labels\":[],\"dependencies\":\"corrupt\"}";
        let rbd = audit_issues_jsonl("synthetic", bad_deps, "BD-240");
        assert!(!rbd.ok());
        assert!(!rbd.failures.is_empty());

        let internal_forbidden = [
            row_json("fpl-240", "BD-240", &["m0"], &["fpl-bd-090-abc"]),
            row_json("fpl-bd-090-abc", "bd-090", &[], &[]),
        ]
        .join("\n");
        let rif = audit_issues_jsonl("synthetic", &internal_forbidden, "BD-240");
        assert!(!rif.ok());
        assert_eq!(rif.forbidden_nodes, vec!["bd-090"]);
    }

    #[test]
    fn check_closure_live_repo_bd240_passes_when_beads_present() {
        let issues = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("workspace root")
            .join(".beads/issues.jsonl");
        if issues.is_file() {
            let rep = audit_issues_file(&issues, "BD-240").expect("audit live .beads/issues.jsonl");
            assert!(rep.ok(), "live BD-240 closure check failed: {rep:?}");
            assert!(
                rep.closure_count_excluding_root >= 60,
                "unexpectedly small BD-240 closure: {}",
                rep.closure_count_excluding_root
            );
        }
    }
}
