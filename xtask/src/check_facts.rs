#![forbid(unsafe_code)]

//! BD-097 AC #6: `xtask check-facts` — enforces §0.7 rule 2 and §51.2 rule 1 (A-10):
//! every `[FACT]` assertion in `docs/delivery/` (or explicit `--doc` files) must cite
//! an eligible passing `gtr_` record (measured_denominators > 0, valid non-zero
//! `log_digest` and `trace_digest`, not invalidated/withdrawn; composite umbrella
//! passes must cite non-empty eligible passing child `gtr_` records).
//!
//! Std-only; reuses `crate::json`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::json::{self, Json};

#[derive(Debug, Clone)]
pub struct GateRecordFactRow {
    pub record_id: String,
    pub gate_id: String,
    pub outcome: String,
    pub claim_kind: String,
    pub measured_denominators: u64,
    pub log_digest: String,
    pub trace_digest: String,
    pub invalidated: bool,
    pub composite: bool,
    pub children: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactViolation {
    pub path: String,
    pub line: usize,
    pub code: &'static str,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct FactCheckReport {
    pub docs_scanned: usize,
    pub fact_lines_checked: usize,
    pub records_loaded: usize,
    pub violations: Vec<FactViolation>,
}

impl FactCheckReport {
    pub fn ok(&self) -> bool {
        self.violations.is_empty()
    }

    pub fn to_json(&self) -> Json {
        let mut root = BTreeMap::new();
        root.insert("check".into(), Json::Str("check-facts".into()));
        root.insert("ok".into(), Json::Bool(self.ok()));
        root.insert("docs_scanned".into(), Json::Number(self.docs_scanned.to_string()));
        root.insert(
            "fact_lines_checked".into(),
            Json::Number(self.fact_lines_checked.to_string()),
        );
        root.insert(
            "records_loaded".into(),
            Json::Number(self.records_loaded.to_string()),
        );
        root.insert(
            "violation_count".into(),
            Json::Number(self.violations.len().to_string()),
        );
        let viols = self
            .violations
            .iter()
            .map(|v| {
                let mut m = BTreeMap::new();
                m.insert("path".into(), Json::Str(v.path.clone()));
                m.insert("line".into(), Json::Number(v.line.to_string()));
                m.insert("code".into(), Json::Str(v.code.into()));
                m.insert("detail".into(), Json::Str(v.detail.clone()));
                Json::Object(m)
            })
            .collect();
        root.insert("violations".into(), Json::Array(viols));
        Json::Object(root)
    }
}

pub fn run(args: &[String]) -> ExitCode {
    let mut root = PathBuf::from(".");
    let mut docs: Vec<PathBuf> = Vec::new();
    let mut records_path: Option<PathBuf> = None;
    let mut json_mode = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--root" if i + 1 < args.len() => {
                root = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--doc" if i + 1 < args.len() => {
                docs.push(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--records" if i + 1 < args.len() => {
                records_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--json" => {
                json_mode = true;
                i += 1;
            }
            "--help" | "-h" => {
                eprintln!(
                    "Usage: xtask check-facts [--root <dir>] [--doc <md-file>]... [--records <gtr-json>] [--json]"
                );
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("check-facts: unknown or incomplete option `{other}`");
                return ExitCode::from(2);
            }
        }
    }

    let records = match records_path {
        Some(ref p) => match load_records_json(p) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("check-facts: failed loading {}: {e}", p.display());
                return ExitCode::from(2);
            }
        },
        None => BTreeMap::new(),
    };

    if docs.is_empty() {
        let delivery_dir = root.join("docs").join("delivery");
        if delivery_dir.is_dir() {
            collect_markdown_files(&delivery_dir, &mut docs);
        }
    }
    docs.sort();

    let report = match check_docs(&docs, &records) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("check-facts: {e}");
            return ExitCode::from(2);
        }
    };

    if json_mode {
        println!("{}", report.to_json().to_canonical_json());
    } else if report.ok() {
        println!(
            "check-facts: OK (docs={}, fact_lines={}, records={})",
            report.docs_scanned, report.fact_lines_checked, report.records_loaded
        );
    } else {
        eprintln!(
            "check-facts: FAILED ({} violation(s) across {} docs)",
            report.violations.len(),
            report.docs_scanned
        );
        for v in &report.violations {
            eprintln!("  {}:{}: [{}] {}", v.path, v.line, v.code, v.detail);
        }
    }

    if report.ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn collect_markdown_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|x| x.path())).collect();
    entries.sort();
    for p in entries {
        let Ok(meta) = fs::symlink_metadata(&p) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            collect_markdown_files(&p, out);
        } else if meta.is_file() && p.extension().and_then(|s| s.to_str()) == Some("md") {
            out.push(p);
        }
    }
}

pub fn load_records_json(path: &Path) -> Result<BTreeMap<String, GateRecordFactRow>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("read error: {e}"))?;
    let val = json::parse(&text).map_err(|e| format!("json parse error: {e}"))?;
    let arr = if let Some(a) = val.as_array() {
        a
    } else if let Some(a) = val.as_object().and_then(|o| o.get("records")).and_then(Json::as_array) {
        a
    } else if let Some(a) = val
        .as_object()
        .and_then(|o| o.get("data"))
        .and_then(Json::as_object)
        .and_then(|o| o.get("records"))
        .and_then(Json::as_array)
    {
        a
    } else {
        return Err("expected JSON array or {records:[...]}".into());
    };

    let mut out = BTreeMap::new();
    for item in arr {
        let Some(obj) = item.as_object() else {
            return Err("gate record entry must be a JSON object".into());
        };
        let record_id = obj
            .get("record_id")
            .and_then(Json::as_str)
            .ok_or_else(|| "gate record missing record_id".to_owned())?
            .to_owned();
        let gate_id = obj
            .get("gate_id")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_owned();
        let outcome = obj
            .get("outcome")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_ascii_uppercase();
        let claim_kind = obj
            .get("claim_kind")
            .and_then(Json::as_str)
            .unwrap_or("")
            .trim()
            .to_ascii_uppercase();
        let measured_denominators = match obj.get("measured_denominators") {
            Some(Json::Number(s)) | Some(Json::Str(s)) => s.parse::<u64>().unwrap_or(0),
            _ => 0,
        };
        let log_digest = obj
            .get("log_digest")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_owned();
        let trace_digest = obj
            .get("trace_digest")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_owned();
        let invalidated = obj.get("invalidated").and_then(Json::as_bool).unwrap_or(false)
            || obj.get("withdrawn").and_then(Json::as_bool).unwrap_or(false);
        let composite = obj.get("composite").and_then(Json::as_bool).unwrap_or(false);
        let children = match obj.get("children") {
            None | Some(Json::Null) => Vec::new(),
            Some(Json::Array(a)) => {
                let mut kids = Vec::with_capacity(a.len());
                for v in a {
                    let Some(s) = v.as_str() else {
                        return Err(format!(
                            "gate record `{record_id}` has non-string entry in children[]"
                        ));
                    };
                    kids.push(s.to_owned());
                }
                kids
            }
            Some(_) => {
                return Err(format!("gate record `{record_id}` children must be a JSON array"));
            }
        };
        if out.contains_key(&record_id) {
            return Err(format!("duplicate gate record_id `{record_id}`"));
        }
        out.insert(
            record_id.clone(),
            GateRecordFactRow {
                record_id,
                gate_id,
                outcome,
                claim_kind,
                measured_denominators,
                log_digest,
                trace_digest,
                invalidated,
                composite,
                children,
            },
        );
    }
    Ok(out)
}

pub fn check_docs(
    docs: &[PathBuf],
    records: &BTreeMap<String, GateRecordFactRow>,
) -> Result<FactCheckReport, String> {
    let mut violations = Vec::new();
    let mut fact_lines_checked = 0usize;
    for path in docs {
        let content = fs::read_to_string(path)
            .map_err(|e| format!("read {}: {e}", path.display()))?;
        let display_path = path.display().to_string();
        let mut fence: Option<(u8, usize)> = None;
        for (idx, line) in content.lines().enumerate() {
            let trimmed = line.trim_start();
            if let Some((fch, flen)) = fence {
                let run = trimmed.bytes().take_while(|&b| b == fch).count();
                if run >= flen && trimmed[run..].trim().is_empty() {
                    fence = None;
                }
                continue;
            }
            if let Some(first) = trimmed.as_bytes().first().copied()
                && (first == b'`' || first == b'~')
            {
                let run = trimmed.bytes().take_while(|&b| b == first).count();
                if run >= 3 {
                    // CommonMark: backtick info strings cannot contain backticks.
                    if first == b'~' || !trimmed[run..].contains('`') {
                        fence = Some((first, run));
                        continue;
                    }
                }
            }
            if !line_has_fact_tag(line) {
                continue;
            }
            fact_lines_checked += 1;
            let line_no = idx + 1;
            let cited = extract_gtr_ids(line);
            if cited.is_empty() {
                violations.push(FactViolation {
                    path: display_path.clone(),
                    line: line_no,
                    code: "missing_gtr_citation",
                    detail: "[FACT] assertion cites no gtr_<16hex> witness record (§0.7 rule 2)".into(),
                });
                continue;
            }
            for gtr in cited {
                let mut visiting = BTreeSet::new();
                validate_record(&display_path, line_no, &gtr, records, &mut visiting, &mut violations);
            }
        }
    }
    Ok(FactCheckReport {
        docs_scanned: docs.len(),
        fact_lines_checked,
        records_loaded: records.len(),
        violations,
    })
}

fn validate_record(
    path: &str,
    line: usize,
    gtr_id: &str,
    records: &BTreeMap<String, GateRecordFactRow>,
    visiting: &mut BTreeSet<String>,
    violations: &mut Vec<FactViolation>,
) {
    let Some(rec) = records.get(gtr_id) else {
        violations.push(FactViolation {
            path: path.to_owned(),
            line,
            code: "unknown_gtr_record",
            detail: format!("cited gate record `{gtr_id}` was not found in loaded CELL-GATE records"),
        });
        return;
    };
    if !visiting.insert(gtr_id.to_owned()) {
        violations.push(FactViolation {
            path: path.to_owned(),
            line,
            code: "cyclic_composite_child",
            detail: format!("composite gate record `{gtr_id}` references itself transitively"),
        });
        return;
    }
    if rec.record_id != gtr_id {
        violations.push(FactViolation {
            path: path.to_owned(),
            line,
            code: "mismatched_record_id",
            detail: format!("gate record key `{gtr_id}` mismatches payload record_id `{}`", rec.record_id),
        });
    }
    if rec.invalidated {
        violations.push(FactViolation {
            path: path.to_owned(),
            line,
            code: "invalidated_gtr",
            detail: format!("cited gate record `{gtr_id}` ({}) is invalidated or withdrawn", rec.gate_id),
        });
    }
    if rec.claim_kind == "D" {
        violations.push(FactViolation {
            path: path.to_owned(),
            line,
            code: "descriptive_only_gtr",
            detail: format!(
                "cited gate record `{gtr_id}` ({}) has claim_kind `D` (descriptive census only; cannot qualify a K/P/R [FACT])",
                rec.gate_id
            ),
        });
    }
    if rec.outcome != "PASS" {
        violations.push(FactViolation {
            path: path.to_owned(),
            line,
            code: "non_passing_gtr",
            detail: format!("cited gate record `{gtr_id}` ({}) has outcome `{}` (PASS required)", rec.gate_id, rec.outcome),
        });
    }
    if rec.measured_denominators == 0 {
        violations.push(FactViolation {
            path: path.to_owned(),
            line,
            code: "zero_measured_denominators",
            detail: format!("cited gate record `{gtr_id}` ({}) has measured_denominators == 0", rec.gate_id),
        });
    }
    if !is_valid_nonzero_hex64(&rec.log_digest) || !is_valid_nonzero_hex64(&rec.trace_digest) {
        violations.push(FactViolation {
            path: path.to_owned(),
            line,
            code: "invalid_log_or_trace_digest",
            detail: format!("cited gate record `{gtr_id}` ({}) has missing or zero log_digest/trace_digest", rec.gate_id),
        });
    }
    if rec.composite {
        if rec.children.is_empty() {
            violations.push(FactViolation {
                path: path.to_owned(),
                line,
                code: "composite_missing_child",
                detail: format!("composite gate record `{gtr_id}` ({}) declares no typed child gtr_ records (§51.2 / A-10)", rec.gate_id),
            });
        } else {
            for child in &rec.children {
                validate_record(path, line, child, records, visiting, violations);
            }
        }
    }
    visiting.remove(gtr_id);
}

fn line_has_fact_tag(line: &str) -> bool {
    let bytes = line.as_bytes();
    let needle = b"[FACT";
    let mut i = 0;
    while i + needle.len() < bytes.len() {
        if &bytes[i..i + needle.len()] == needle {
            let next = bytes[i + needle.len()];
            if matches!(next, b']' | b',' | b';' | b' ' | b'\t') {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn is_valid_nonzero_hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        && s.bytes().any(|b| b != b'0')
}

fn extract_gtr_ids(line: &str) -> Vec<String> {
    let bytes = line.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 20 <= bytes.len() {
        if &bytes[i..i + 4] == b"gtr_" {
            let hex = &bytes[i + 4..i + 20];
            let boundary_before = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            let boundary_after = i + 20 == bytes.len() || !bytes[i + 20].is_ascii_alphanumeric();
            if boundary_before
                && boundary_after
                && hex.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            {
                if let Ok(id) = std::str::from_utf8(&bytes[i..i + 20]) {
                    out.push(id.to_owned());
                }
                i += 20;
                continue;
            }
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn good_record(id: &str, gate: &str) -> GateRecordFactRow {
        GateRecordFactRow {
            record_id: id.into(),
            gate_id: gate.into(),
            outcome: "PASS".into(),
            claim_kind: "K".into(),
            measured_denominators: 10,
            log_digest: "a".repeat(64),
            trace_digest: "b".repeat(64),
            invalidated: false,
            composite: false,
            children: Vec::new(),
        }
    }

    fn write_temp_doc(name: &str, body: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "xtask_check_facts_{name}_{}.md",
            std::process::id()
        ));
        fs::write(&p, body).expect("write temp doc");
        p
    }

    #[test]
    fn check_facts_accepts_eligible_pass_and_ignores_target_and_fenced_blocks() {
        let doc = write_temp_doc(
            "pass",
            "# Delivery\n\n[TARGET] Planned metric 99.9%.\n[HYP] Exploratory check.\n```md\n[FACT] Example inside code fence.\n```\n[FACT] KA-RB-01 exact match (witness gtr_0123456789abcdef).\n",
        );
        let recs = BTreeMap::from([(
            "gtr_0123456789abcdef".into(),
            good_record("gtr_0123456789abcdef", "GATE-RB-01"),
        )]);
        let rep = check_docs(&[doc], &recs).expect("check docs");
        assert!(rep.ok(), "unexpected violations: {:?}", rep.violations);
        assert_eq!(rep.fact_lines_checked, 1);
    }

    #[test]
    fn check_facts_rejects_missing_citation_fail_not_run_zero_denom_and_invalid_log() {
        let doc = write_temp_doc(
            "neg",
            "[FACT] Uncited number 42.\n\
             [FACT] Failed gate gtr_1111111111111111.\n\
             [FACT] Not-run gate gtr_2222222222222222.\n\
             [FACT] Zero denom gtr_3333333333333333.\n\
             [FACT] Bad log gtr_4444444444444444.\n\
             [FACT] Invalidated gtr_5555555555555555.\n",
        );
        let mut r_fail = good_record("gtr_1111111111111111", "GATE-RB-01");
        r_fail.outcome = "FAIL".into();
        let mut r_nr = good_record("gtr_2222222222222222", "GATE-RB-01");
        r_nr.outcome = "NOT-RUN".into();
        let mut r_zero = good_record("gtr_3333333333333333", "GATE-RB-01");
        r_zero.measured_denominators = 0;
        let mut r_log = good_record("gtr_4444444444444444", "GATE-RB-01");
        r_log.log_digest = "0".repeat(64);
        let mut r_inv = good_record("gtr_5555555555555555", "GATE-RB-01");
        r_inv.invalidated = true;

        let recs = BTreeMap::from([
            (r_fail.record_id.clone(), r_fail),
            (r_nr.record_id.clone(), r_nr),
            (r_zero.record_id.clone(), r_zero),
            (r_log.record_id.clone(), r_log),
            (r_inv.record_id.clone(), r_inv),
        ]);
        let rep = check_docs(&[doc], &recs).expect("check docs");
        assert!(!rep.ok());
        let codes: BTreeSet<&str> = rep.violations.iter().map(|v| v.code).collect();
        assert!(codes.contains("missing_gtr_citation"));
        assert!(codes.contains("non_passing_gtr"));
        assert!(codes.contains("zero_measured_denominators"));
        assert!(codes.contains("invalid_log_or_trace_digest"));
        assert!(codes.contains("invalidated_gtr"));
    }

    #[test]
    fn check_facts_enforces_a10_composite_child_requirements() {
        let doc = write_temp_doc(
            "comp",
            "[FACT] Composite without children gtr_aaaa000000000001.\n\
             [FACT] Composite with failing child gtr_aaaa000000000002.\n",
        );
        let mut empty_comp = good_record("gtr_aaaa000000000001", "GATE-RB-01");
        empty_comp.composite = true;
        let mut bad_child = good_record("gtr_bbbb000000000002", "KA-RB-01");
        bad_child.outcome = "FAIL".into();
        let mut failing_comp = good_record("gtr_aaaa000000000002", "GATE-RB-01");
        failing_comp.composite = true;
        failing_comp.children = vec![bad_child.record_id.clone()];

        let recs = BTreeMap::from([
            (empty_comp.record_id.clone(), empty_comp),
            (bad_child.record_id.clone(), bad_child),
            (failing_comp.record_id.clone(), failing_comp),
        ]);
        let rep = check_docs(&[doc], &recs).expect("check docs");
        assert!(!rep.ok());
        let codes: BTreeSet<&str> = rep.violations.iter().map(|v| v.code).collect();
        assert!(codes.contains("composite_missing_child"));
        assert!(codes.contains("non_passing_gtr"));
    }

    #[test]
    fn check_facts_catches_qualified_fact_tags_fence_delimiters_descriptive_kind_and_duplicate_ids() {
        let doc = write_temp_doc(
            "qualified_and_fence",
            "```md\n\
             ~~~\n\
             [FACT] Still inside backtick fence after mismatched tilde.\n\
             ```\n\
             [FACT, D-38] Qualified comma fact without gtr.\n\
             [FACT; MOR C023] Qualified semicolon fact gtr_dddd000000000001.\n\
             [FACT V-S] Qualified space fact gtr_dddd000000000002.\n",
        );
        let mut r_desc = good_record("gtr_dddd000000000001", "GATE-RB-01");
        r_desc.claim_kind = "D".into();
        let r_ok = good_record("gtr_dddd000000000002", "GATE-RB-01");
        let recs = BTreeMap::from([
            (r_desc.record_id.clone(), r_desc),
            (r_ok.record_id.clone(), r_ok),
        ]);
        let rep = check_docs(&[doc], &recs).expect("check docs");
        assert_eq!(rep.fact_lines_checked, 3, "mismatched ~~~ must not close ``` fence");
        assert!(!rep.ok());
        let codes: BTreeSet<&str> = rep.violations.iter().map(|v| v.code).collect();
        assert!(codes.contains("missing_gtr_citation"));
        assert!(codes.contains("descriptive_only_gtr"));

        // Duplicate record_id in records JSON must fail closed instead of silently overwriting.
        let dup_json = std::env::temp_dir().join(format!(
            "xtask_check_facts_dup_{}.json",
            std::process::id()
        ));
        fs::write(
            &dup_json,
            r#"{"records":[
                {"record_id":"gtr_eeee000000000001","gate_id":"G1","outcome":"FAIL","measured_denominators":1,"log_digest":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","trace_digest":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"},
                {"record_id":"gtr_eeee000000000001","gate_id":"G1","outcome":"PASS","measured_denominators":1,"log_digest":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","trace_digest":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}
            ]}"#,
        )
        .expect("write dup json");
        let err = load_records_json(&dup_json).expect_err("duplicate record_id must fail");
        assert!(err.contains("duplicate gate record_id"), "unexpected err: {err}");

        // Non-string children entry must fail closed instead of silently dropping.
        let bad_kids = std::env::temp_dir().join(format!(
            "xtask_check_facts_badkids_{}.json",
            std::process::id()
        ));
        fs::write(
            &bad_kids,
            r#"{"records":[{"record_id":"gtr_ffff000000000001","gate_id":"G1","outcome":"PASS","composite":true,"children":[123]}]}"#,
        )
        .expect("write bad kids");
        let err_kids = load_records_json(&bad_kids).expect_err("non-string children must fail");
        assert!(err_kids.contains("non-string"), "unexpected err: {err_kids}");
    }
}
