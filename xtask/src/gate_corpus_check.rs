#![forbid(unsafe_code)]

//! BD-304: `xtask gate-corpus-check` — schema, coverage, plan-clause, §52.6 count,
//! digest, and three-runner independence validator for `FIX-GATE-GATE-01`
//! (`tests/fixtures/gate_gate_01/`). Pure stdlib, zero production dependency (`INV-COUP-01`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::check_roster;
use crate::hash::{blake3, is_valid_blake3_digest, is_valid_sha256_digest, sha256};
use crate::json::{self, Json};
use crate::toml_lite::{self, Value as TomlVal};

const EXPECTED_CORPUS_ID: &str = "FIX-GATE-GATE-01";
const SEC_52_6_RECORDS: i64 = 337;
const SEC_52_6_IDS: i64 = 375;
const SEC_52_6_INT_ROWS: i64 = 9;

/// Exact 63 seeded case IDs required by BD-304 (§51.10, §52.3 GATE-GATE-01, §52.4, §52.6, A-10, D1).
pub const REQUIRED_CASES: &[&str] = &[
    // 16 import-validation cases
    "orphan_id",
    "duplicate_definition",
    "alias_not_canonical",
    "family_unexpanded",
    "missing_producer",
    "producer_outside_closure",
    "stage_rendered_twice",
    "cadence_only_requirement",
    "later_only_prerequisite",
    "indirect_dependency_on_receipt",
    "cycle_through_milestone",
    "impossible_branch_reachable_bead",
    "fallback_without_independent_producer",
    "dlv_own_input",
    "m2_unresolved_child_without_parent",
    "count_mismatch",
    // 14 gate check (§51.10) cases
    "hard_stop_response_ran",
    "valid_t1_kill",
    "t1_unqualified_result",
    "required_run_no_artifact",
    "newer_same_subject_fail_new_digest",
    "sibling_scope_pass_no_rescue",
    "cited_receipt_now_invalid_stage",
    "unchanged_consumer_invalidated_oracle",
    "replacement_oracle",
    "invalidation_between_preview_and_release",
    "denied_owner_item",
    "earlier_commit_without_replay",
    "not_run_permitted_reason",
    "not_run_unpermitted_reason",
    // 4 typed-result cases
    "composite_pass_no_child_kind",
    "child_without_own_evidence",
    "store01_fast_but_wrong",
    "store01_correct_but_slow",
    // 3 D1 admission cases
    "int_as_001_missing_profile",
    "int_as_001_wrong_profile",
    "int_as_001_both_profiles_pass",
    // 1 log-binding case
    "gtr_cites_invalid_log",
    // 25 M0-membership / producer-identity / link-boundary cases
    "core02_child_missing_golden",
    "core02_child_missing_static",
    "core02_child_missing_export_fuzz",
    "core02_child_failing",
    "core02_all_three_pass",
    "coup04_mr_1_missing",
    "coup04_mr_2_missing",
    "coup04_mr_3_missing",
    "coup04_mr_4_missing",
    "coup02_live_dependency_missing",
    "duplicate_producer_same_stage",
    "rb01_provenance_root_hole",
    "rb01_replay_root_hole",
    "rb01_cross_cut",
    "rb01_stage_f_as_k",
    "rb01_wrong_subject_lineage_root",
    "sys_slot_receipt_match",
    "sys_slot_receipt_mismatch",
    "cross_profile_reuse",
    "stage_class_relabelled",
    "record_only_unavailable_named_input",
    "missing_mandatory_synthetic_row",
    "conditional_open_default_branch",
    "future_membership_declared_only",
    "coupon_link_in_production_closure",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateCorpusDefect {
    pub code: String,
    pub case_id: Option<String>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateCorpusReport {
    pub ok: bool,
    pub corpus_id: String,
    pub manifest_digest: String,
    pub review_status: String,
    pub case_count: usize,
    pub defects: Vec<GateCorpusDefect>,
}

fn defect(code: &str, case_id: Option<&str>, detail: impl Into<String>) -> GateCorpusDefect {
    GateCorpusDefect {
        code: code.to_owned(),
        case_id: case_id.map(ToOwned::to_owned),
        detail: detail.into(),
    }
}

fn load_covered_runners(roster_path: &Path) -> Result<BTreeSet<String>, String> {
    let raw = fs::read_to_string(roster_path)
        .map_err(|e| format!("read {}: {e}", roster_path.display()))?;
    let roster = check_roster::parse_roster_str(&raw, &roster_path.display().to_string())?;
    Ok(roster
        .runners
        .into_iter()
        .filter(|r| r.covered)
        .map(|r| r.runner_id)
        .collect())
}

/// Who captured, built and reviewed a corpus or one of its cases, and the review's status, as its record says.
struct Provenance<'a> {
    captured_by: &'a str,
    bd097_impl: &'a str,
    reviewer: &'a str,
    review_status: &'a str,
}

fn check_independence(
    defects: &mut Vec<GateCorpusDefect>,
    case_id: Option<&str>,
    who: Provenance<'_>,
    covered: &BTreeSet<String>,
    allow_pending_review: bool,
) {
    let Provenance { captured_by, bd097_impl, reviewer, review_status } = who;
    if captured_by.is_empty() || !covered.contains(captured_by) {
        defects.push(defect(
            "uncovered_author",
            case_id,
            format!("captured_by `{captured_by}` is not a covered runner"),
        ));
    }
    if bd097_impl.is_empty() || !covered.contains(bd097_impl) {
        defects.push(defect(
            "uncovered_implementer",
            case_id,
            format!("bd097_implementer `{bd097_impl}` is not a covered runner"),
        ));
    }
    if !captured_by.is_empty() && captured_by == bd097_impl {
        defects.push(defect(
            "author_is_bd097_implementer",
            case_id,
            format!("captured_by `{captured_by}` must differ from bd097_implementer"),
        ));
    }
    if !reviewer.is_empty() {
        if !covered.contains(reviewer) {
            defects.push(defect(
                "uncovered_reviewer",
                case_id,
                format!("reviewer `{reviewer}` is not a covered runner"),
            ));
        }
        if reviewer == captured_by {
            defects.push(defect(
                "self_review",
                case_id,
                format!("reviewer `{reviewer}` equals captured_by"),
            ));
        }
        if reviewer == bd097_impl {
            defects.push(defect(
                "reviewer_is_bd097_implementer",
                case_id,
                format!("reviewer `{reviewer}` equals bd097_implementer"),
            ));
        }
    }
    if !allow_pending_review {
        if review_status != "reviewed" {
            defects.push(defect(
                "review_pending",
                case_id,
                format!("strict check requires review_status=\"reviewed\", got \"{review_status}\""),
            ));
        }
        if reviewer.is_empty() {
            defects.push(defect(
                "missing_reviewer",
                case_id,
                "strict check requires non-empty independent reviewer",
            ));
        }
    } else if review_status != "reviewed" && review_status != "pending_independent_review" {
        defects.push(defect(
            "invalid_review_status",
            case_id,
            format!("invalid review_status `{review_status}`"),
        ));
    }
}

pub fn validate_gate_corpus(
    corpus_dir: &Path,
    roster_path: &Path,
    allow_pending_review: bool,
) -> GateCorpusReport {
    let mut defects = Vec::new();
    let mut report = GateCorpusReport {
        ok: false,
        corpus_id: String::new(),
        manifest_digest: String::new(),
        review_status: String::new(),
        case_count: 0,
        defects: Vec::new(),
    };

    let covered = match load_covered_runners(roster_path) {
        Ok(c) => c,
        Err(e) => {
            report.defects.push(defect("roster_error", None, e));
            return report;
        }
    };

    let manifest_path = corpus_dir.join("manifest.json");
    let manifest_bytes = match fs::read(&manifest_path) {
        Ok(b) => b,
        Err(e) => {
            report.defects.push(defect(
                "missing_manifest",
                None,
                format!("read {}: {e}", manifest_path.display()),
            ));
            return report;
        }
    };
    report.manifest_digest = blake3::prefixed_digest(&manifest_bytes);
    let manifest_str = match String::from_utf8(manifest_bytes) {
        Ok(s) => s,
        Err(e) => {
            report.defects.push(defect("manifest_utf8", None, e.to_string()));
            return report;
        }
    };
    let manifest = match json::parse(&manifest_str) {
        Ok(v) => v,
        Err(e) => {
            report.defects.push(defect("manifest_parse", None, e));
            return report;
        }
    };

    if manifest.get("schema").and_then(Json::as_str) != Some("fpline.gate_gate_01_manifest/1") {
        defects.push(defect("invalid_manifest_schema", None, "expected schema fpline.gate_gate_01_manifest/1"));
    }
    let cid = manifest.get("corpus_id").and_then(Json::as_str).unwrap_or("");
    report.corpus_id = cid.to_owned();
    if cid != EXPECTED_CORPUS_ID {
        defects.push(defect("invalid_corpus_id", None, format!("expected {EXPECTED_CORPUS_ID}, got {cid}")));
    }

    // Verify §52.6 counts pinned in manifest.
    if let Some(cnts) = manifest.get("section_52_6_counts") {
        let recs = cnts.get("records").and_then(Json::as_i64).unwrap_or(-1);
        let ids = cnts.get("ids").and_then(Json::as_i64).unwrap_or(-1);
        let ints = cnts.get("int_rows").and_then(Json::as_i64).unwrap_or(-1);
        if recs != SEC_52_6_RECORDS || ids != SEC_52_6_IDS || ints != SEC_52_6_INT_ROWS {
            defects.push(defect(
                "section_52_6_count_mismatch",
                None,
                format!("expected ({SEC_52_6_RECORDS},{SEC_52_6_IDS},{SEC_52_6_INT_ROWS}), got ({recs},{ids},{ints})"),
            ));
        }
    } else {
        defects.push(defect("missing_section_52_6_counts", None, "manifest missing section_52_6_counts"));
    }

    let m_author = manifest.get("captured_by").and_then(Json::as_str).unwrap_or("").trim();
    let m_impl = manifest.get("bd097_implementer").and_then(Json::as_str).unwrap_or("").trim();
    let m_rev = manifest.get("reviewer").and_then(Json::as_str).unwrap_or("").trim();
    let m_status = manifest.get("review_status").and_then(Json::as_str).unwrap_or("").trim();
    report.review_status = m_status.to_owned();
    check_independence(
        &mut defects,
        None,
        Provenance { captured_by: m_author, bd097_impl: m_impl, reviewer: m_rev, review_status: m_status },
        &covered,
        allow_pending_review,
    );

    let Some(cases_arr) = manifest.get("cases").and_then(Json::as_array) else {
        report.defects = defects;
        report.defects.push(defect("missing_cases_array", None, "manifest missing `cases` array"));
        return report;
    };
    report.case_count = cases_arr.len();

    let required: BTreeSet<&str> = REQUIRED_CASES.iter().copied().collect();
    let mut seen: BTreeSet<String> = BTreeSet::new();

    for entry in cases_arr {
        let Some(case_id) = entry.get("case_id").and_then(Json::as_str) else {
            defects.push(defect("missing_case_id", None, "manifest case entry missing case_id"));
            continue;
        };
        if !seen.insert(case_id.to_owned()) {
            defects.push(defect("duplicate_case_id", Some(case_id), "duplicate case_id in manifest.json"));
            continue;
        }
        if !required.contains(case_id) {
            defects.push(defect("unexpected_case_id", Some(case_id), "case_id is not in BD-304 required roster"));
        }

        let cdir = corpus_dir.join(case_id);
        let read_file = |name: &str, defects: &mut Vec<GateCorpusDefect>| -> Option<Vec<u8>> {
            let p = cdir.join(name);
            match fs::read(&p) {
                Ok(b) => Some(b),
                Err(e) => {
                    defects.push(defect("missing_case_file", Some(case_id), format!("missing {name}: {e}")));
                    None
                }
            }
        };

        let gates_b = read_file("gates.toml", &mut defects);
        let records_b = read_file("records.ndjson", &mut defects);
        let cut_b = read_file("cut.json", &mut defects);
        let expected_b = read_file("expected.json", &mut defects);
        let capture_b = read_file("capture.json", &mut defects);

        let (Some(gates_b), Some(records_b), Some(cut_b), Some(expected_b), Some(capture_b)) =
            (gates_b, records_b, cut_b, expected_b, capture_b)
        else {
            continue;
        };

        // Parse & validate gates.toml
        match std::str::from_utf8(&gates_b)
            .map_err(|e| e.to_string())
            .and_then(toml_lite::parse)
        {
            Ok(doc) => {
                if doc.root.get("schema").and_then(TomlVal::as_i64) != Some(1)
                    || doc.root.get("registry").and_then(TomlVal::as_str) != Some("gates")
                {
                    defects.push(defect("invalid_gates_toml_header", Some(case_id), "gates.toml requires schema=1 and registry=\"gates\""));
                }
            }
            Err(e) => defects.push(defect("invalid_gates_toml", Some(case_id), e)),
        }

        // Parse & validate records.ndjson
        match std::str::from_utf8(&records_b) {
            Ok(txt) => {
                for (li, line) in txt.lines().enumerate() {
                    if line.trim().is_empty() {
                        continue;
                    }
                    match json::parse(line) {
                        Ok(v) => {
                            if v.get("schema").and_then(Json::as_str) != Some("gtr/1") {
                                defects.push(defect(
                                    "invalid_record_schema",
                                    Some(case_id),
                                    format!("records.ndjson line {} missing schema=gtr/1", li + 1),
                                ));
                            }
                        }
                        Err(e) => defects.push(defect(
                            "invalid_records_ndjson",
                            Some(case_id),
                            format!("line {}: {e}", li + 1),
                        )),
                    }
                }
            }
            Err(e) => defects.push(defect("records_utf8", Some(case_id), e.to_string())),
        }

        // Parse & validate cut.json
        match std::str::from_utf8(&cut_b)
            .map_err(|e| e.to_string())
            .and_then(json::parse)
        {
            Ok(v) => {
                if v.get("schema").and_then(Json::as_str) != Some("fpline.gate_cut/1") {
                    defects.push(defect("invalid_cut_schema", Some(case_id), "cut.json missing schema=fpline.gate_cut/1"));
                }
            }
            Err(e) => defects.push(defect("invalid_cut_json", Some(case_id), e)),
        }

        // Parse & validate expected.json
        match std::str::from_utf8(&expected_b)
            .map_err(|e| e.to_string())
            .and_then(json::parse)
        {
            Ok(v) => {
                if v.get("case_id").and_then(Json::as_str) != Some(case_id) {
                    defects.push(defect("expected_case_id_mismatch", Some(case_id), "expected.json case_id mismatch"));
                }
                let clauses = v.get("plan_clauses").and_then(Json::as_array);
                if clauses.is_none_or(|a| a.is_empty() || a.iter().any(|x| x.as_str().is_none_or(|s| s.trim().is_empty()))) {
                    defects.push(defect("missing_plan_clause", Some(case_id), "expected.json must cite at least one plan clause"));
                }
                if v.get("rule_id").and_then(Json::as_str).is_none_or(|s| s.trim().is_empty()) {
                    defects.push(defect("missing_rule_id", Some(case_id), "expected.json missing rule_id"));
                }
            }
            Err(e) => defects.push(defect("invalid_expected_json", Some(case_id), e)),
        }

        // Parse & validate capture.json + digest recomputation
        let exp_b3 = blake3::prefixed_digest(&expected_b);
        let cap_b3 = blake3::prefixed_digest(&capture_b);
        if entry.get("expected_blake3").and_then(Json::as_str) != Some(exp_b3.as_str()) {
            defects.push(defect("manifest_expected_digest_mismatch", Some(case_id), "manifest expected_blake3 mismatch"));
        }
        if entry.get("capture_blake3").and_then(Json::as_str) != Some(cap_b3.as_str()) {
            defects.push(defect("manifest_capture_digest_mismatch", Some(case_id), "manifest capture_blake3 mismatch"));
        }

        match std::str::from_utf8(&capture_b)
            .map_err(|e| e.to_string())
            .and_then(json::parse)
        {
            Ok(cap) => {
                if cap.get("schema").and_then(Json::as_str) != Some("FMT-ORACLE-1") {
                    defects.push(defect("invalid_capture_schema", Some(case_id), "capture.json schema must be FMT-ORACLE-1"));
                }
                let cmd = cap.get("command").and_then(Json::as_str).unwrap_or("");
                if cmd.contains("fpline ") || cmd.contains("fplined") || cmd.contains("cargo run") {
                    defects.push(defect("candidate_generated_oracle", Some(case_id), format!("forbidden command `{cmd}`")));
                }
                check_independence(
                    &mut defects,
                    Some(case_id),
                    Provenance {
                        captured_by: cap.get("captured_by").and_then(Json::as_str).unwrap_or("").trim(),
                        bd097_impl: cap.get("bd097_implementer").and_then(Json::as_str).unwrap_or("").trim(),
                        reviewer: cap.get("reviewer").and_then(Json::as_str).unwrap_or("").trim(),
                        review_status: cap.get("review_status").and_then(Json::as_str).unwrap_or("").trim(),
                    },
                    &covered,
                    allow_pending_review,
                );
                let files_check: [(&str, &[u8]); 4] = [
                    ("gates.toml", &gates_b),
                    ("records.ndjson", &records_b),
                    ("cut.json", &cut_b),
                    ("expected.json", &expected_b),
                ];
                if let Some(fobj) = cap.get("files") {
                    for (fname, fbytes) in files_check {
                        let obs_b3 = blake3::prefixed_digest(fbytes);
                        let obs_s256 = sha256::prefixed_digest(fbytes);
                        let dec_b3 = fobj.get(fname).and_then(|x| x.get("blake3")).and_then(Json::as_str).unwrap_or("");
                        let dec_s256 = fobj.get(fname).and_then(|x| x.get("sha256")).and_then(Json::as_str).unwrap_or("");
                        if !is_valid_blake3_digest(dec_b3) || dec_b3 != obs_b3 {
                            defects.push(defect("digest_mismatch", Some(case_id), format!("{fname} blake3 mismatch")));
                        }
                        if !is_valid_sha256_digest(dec_s256) || dec_s256 != obs_s256 {
                            defects.push(defect("digest_mismatch", Some(case_id), format!("{fname} sha256 mismatch")));
                        }
                    }
                } else {
                    defects.push(defect("missing_capture_files", Some(case_id), "capture.json missing `files` map"));
                }
                let mut in_buf = Vec::with_capacity(gates_b.len() + records_b.len() + cut_b.len() + 2);
                in_buf.extend_from_slice(&gates_b);
                in_buf.push(0);
                in_buf.extend_from_slice(&records_b);
                in_buf.push(0);
                in_buf.extend_from_slice(&cut_b);
                let obs_in = blake3::prefixed_digest(&in_buf);
                if cap.get("inputs_digest").and_then(Json::as_str) != Some(obs_in.as_str()) {
                    defects.push(defect("inputs_digest_mismatch", Some(case_id), "capture.json inputs_digest mismatch"));
                }
                if cap.get("outputs_digest").and_then(Json::as_str) != Some(exp_b3.as_str()) {
                    defects.push(defect("outputs_digest_mismatch", Some(case_id), "capture.json outputs_digest mismatch"));
                }
            }
            Err(e) => defects.push(defect("invalid_capture_json", Some(case_id), e)),
        }
    }

    for req in &required {
        if !seen.contains(*req) {
            defects.push(defect("missing_required_case", Some(req), format!("missing required BD-304 case `{req}`")));
        }
    }

    report.ok = defects.is_empty();
    report.defects = defects;
    report
}

fn render_report_json(r: &GateCorpusReport) -> String {
    let defs: Vec<Json> = r
        .defects
        .iter()
        .map(|d| {
            let mut m = BTreeMap::new();
            m.insert("code".into(), Json::Str(d.code.clone()));
            m.insert(
                "case_id".into(),
                d.case_id.as_ref().map_or(Json::Null, |c| Json::Str(c.clone())),
            );
            m.insert("detail".into(), Json::Str(d.detail.clone()));
            Json::Object(m)
        })
        .collect();
    let mut root = BTreeMap::new();
    root.insert("case_count".into(), Json::Number(r.case_count.to_string()));
    root.insert("corpus_id".into(), Json::Str(r.corpus_id.clone()));
    root.insert("defect_count".into(), Json::Number(r.defects.len().to_string()));
    root.insert("defects".into(), Json::Array(defs));
    root.insert("manifest_digest".into(), Json::Str(r.manifest_digest.clone()));
    root.insert("ok".into(), Json::Bool(r.ok));
    root.insert("review_status".into(), Json::Str(r.review_status.clone()));
    Json::Object(root).to_canonical_json()
}

pub fn run(args: &[String]) -> ExitCode {
    let mut dir = PathBuf::from("tests/fixtures/gate_gate_01");
    let mut roster = PathBuf::from("docs/delivery/roster.toml");
    let mut allow_pending = false;
    let mut json_out = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--dir" if i + 1 < args.len() => {
                dir = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--roster" if i + 1 < args.len() => {
                roster = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--allow-pending-review" => {
                allow_pending = true;
                i += 1;
            }
            "--json" => {
                json_out = true;
                i += 1;
            }
            "-h" | "--help" => {
                println!("Usage: xtask gate-corpus-check [--dir PATH] [--roster PATH] [--allow-pending-review] [--json]");
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("gate-corpus-check: unknown argument `{other}`");
                return ExitCode::from(2);
            }
        }
    }
    let report = validate_gate_corpus(&dir, &roster, allow_pending);
    if json_out {
        println!("{}", render_report_json(&report));
    } else if report.ok {
        println!(
            "gate-corpus-check: OK ({} cases, status={}, manifest={})",
            report.case_count, report.review_status, report.manifest_digest
        );
    } else {
        eprintln!(
            "gate-corpus-check: FAILED ({} defects across {} cases)",
            report.defects.len(),
            report.case_count
        );
        for d in report.defects.iter().take(25) {
            eprintln!("  [{}] ({:?}) {}", d.code, d.case_id, d.detail);
        }
    }
    if report.ok { ExitCode::SUCCESS } else { ExitCode::from(1) }
}
