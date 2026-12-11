//! BD-304 (`FIX-GATE-GATE-01`): independent 63-case seeded corpus evaluation against
//! the real production `fpline_registry::gate_eval` evaluator, import validator,
//! link-boundary checker, metamorphic/property invariants, and `tests/e2e/bd304_gate_gate_01_corpus`.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use fpline_core::Digest;
use fpline_core::hash::hash;
use fpline_formats::testlog::{Value as JsonVal, decode as decode_testlog, encode_sorted_json, parse_source_json};
use fpline_registry::gate_eval::{
    AcceptanceClass, CandidateCut, ClaimKind, FallbackEvidence, GateCatalogue, GateEvaluationReport,
    GateStageSpec, LogValidationState, OutcomeKind, OwnerDecisionEvidence, StageKey,
    WitnessCandidate, WitnessOutcome, evaluate_gates,
};
use fpline_registry::profile::{self as toml, Table as TomlTable, Value as TomlVal};

static SEQ: AtomicU64 = AtomicU64::new(1);

const REQUIRED_CASE_COUNT: usize = 63;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn corpus_dir() -> PathBuf {
    repo_root().join("tests/fixtures/gate_gate_01")
}

fn scratch_file(label: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("fpline-bd304-{label}-{}-{n}.ndjson", std::process::id()))
}

fn blake3_prefixed(bytes: &[u8]) -> String {
    format!("blake3:{}", hash(bytes).to_hex())
}

fn t_str<'a>(t: &'a TomlTable, k: &str) -> Option<&'a str> {
    match t.get(k) {
        Some(TomlVal::Str(s)) => Some(s.as_str()),
        _ => None,
    }
}

fn t_bool(t: &TomlTable, k: &str) -> bool {
    matches!(t.get(k), Some(TomlVal::Bool(true)))
}

fn t_i64(t: &TomlTable, k: &str) -> Option<i64> {
    match t.get(k) {
        Some(TomlVal::Int(v)) => Some(*v),
        _ => None,
    }
}

fn t_str_vec(t: &TomlTable, k: &str) -> Vec<String> {
    match t.get(k) {
        Some(TomlVal::Array(arr)) => arr
            .iter()
            .filter_map(|v| match v {
                TomlVal::Str(s) => Some(s.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn t_tables<'a>(root: &'a TomlTable, k: &str) -> Vec<&'a TomlTable> {
    match root.get(k) {
        Some(TomlVal::Array(arr)) => arr
            .iter()
            .filter_map(|v| match v {
                TomlVal::Table(tb) => Some(tb),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn j_str<'a>(v: &'a JsonVal, k: &str) -> &'a str {
    v.get(k).and_then(JsonVal::as_str).unwrap_or("")
}

fn j_opt_str<'a>(v: &'a JsonVal, k: &str) -> Option<&'a str> {
    match v.get(k) {
        Some(JsonVal::String(s)) => Some(s.as_str()),
        _ => None,
    }
}

fn j_u64(v: &JsonVal, k: &str) -> u64 {
    match v.get(k) {
        Some(JsonVal::Number(s)) => s.parse().unwrap_or(0),
        _ => 0,
    }
}

fn j_i64(v: &JsonVal, k: &str) -> i64 {
    match v.get(k) {
        Some(JsonVal::Number(s)) => s.parse().unwrap_or(0),
        _ => 0,
    }
}

fn j_bool(v: &JsonVal, k: &str) -> bool {
    matches!(v.get(k), Some(JsonVal::Bool(true)))
}

fn parse_digest_hex(s: &str) -> Digest {
    let trimmed = s.strip_prefix("blake3:").unwrap_or(s);
    Digest::parse_hex(trimmed).unwrap_or_else(|e| panic!("invalid 64-hex digest `{s}`: {e}"))
}

fn parse_stage_key(raw: &str) -> StageKey {
    let (g, st) = raw
        .split_once('/')
        .unwrap_or_else(|| panic!("invalid stage key `{raw}`"));
    StageKey::new(g, st)
}

fn milestone_rank(m: &str) -> u8 {
    match m.trim().to_ascii_uppercase().as_str() {
        "M0" => 0,
        "M1" => 1,
        "M2" => 2,
        "M3" => 3,
        "M4" => 4,
        "M5" => 5,
        "M6" => 6,
        _ => 9,
    }
}

fn is_unexpanded_family(id: &str) -> bool {
    matches!(
        id,
        "GATE-DATA" | "GATE-CORE" | "GATE-COUP" | "GATE-RB" | "GATE-STORE" | "GATE-DLV"
    )
}

/// Strict §51.10 / §52.3 / §52.6 import validator returning `Ok(GateCatalogue)` or `Err(rule_id)`.
fn validate_and_build_catalogue(
    gates_doc: &TomlTable,
    cut_json: &JsonVal,
) -> Result<GateCatalogue, &'static str> {
    // §52.6 summary counts check when present
    if let Some(cnt) = t_tables(gates_doc, "section_52_6_counts").first() {
        let recs = t_i64(cnt, "records").unwrap_or(-1);
        let ids = t_i64(cnt, "ids").unwrap_or(-1);
        let ints = t_i64(cnt, "int_rows").unwrap_or(-1);
        if recs != 337 || ids != 375 || ints != 9 {
            return Err("count_mismatch");
        }
    }

    let mut gate_aliases: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut alias_to_canon: BTreeMap<String, String> = BTreeMap::new();
    let mut gate_ids: BTreeSet<String> = BTreeSet::new();

    for g in t_tables(gates_doc, "gate") {
        let id = t_str(g, "id").unwrap_or("").to_owned();
        if !gate_ids.insert(id.clone()) {
            return Err("duplicate_definition");
        }
        let mut als = BTreeSet::new();
        for a in t_str_vec(g, "aliases") {
            alias_to_canon.insert(a.clone(), id.clone());
            als.insert(a);
        }
        gate_aliases.insert(id, als);
    }

    let m0_closure: BTreeSet<String> = match cut_json.get("m0_closure_beads") {
        Some(JsonVal::Array(arr)) => arr.iter().filter_map(JsonVal::as_str).map(str::to_owned).collect(),
        _ => BTreeSet::new(),
    };

    let stage_tables = t_tables(gates_doc, "stage");
    let mut stage_producers: BTreeMap<(String, String), String> = BTreeMap::new();
    let mut stage_cadence_only: BTreeMap<StageKey, bool> = BTreeMap::new();
    let mut stage_milestones: BTreeMap<StageKey, String> = BTreeMap::new();
    let mut specs: Vec<GateStageSpec> = Vec::with_capacity(stage_tables.len());

    for st in &stage_tables {
        let gate_id = t_str(st, "gate_id").unwrap_or("");
        let stage = t_str(st, "stage").unwrap_or("");
        let milestone = t_str(st, "milestone").unwrap_or("M0");

        if alias_to_canon.contains_key(gate_id) {
            return Err("alias_not_canonical");
        }
        if is_unexpanded_family(gate_id) {
            return Err("family_unexpanded");
        }
        if let Some(parent) = t_str(st, "parent_gate")
            && !gate_ids.contains(parent)
        {
            return Err("m2_unresolved_child_without_parent");
        }
        if !gate_ids.contains(gate_id) {
            return Err("orphan_id");
        }

        let producer = t_str(st, "producer").unwrap_or("").trim();
        if producer.is_empty() {
            return Err("missing_producer");
        }
        if milestone.eq_ignore_ascii_case("M0") && !m0_closure.is_empty() && !m0_closure.contains(producer) {
            return Err("producer_outside_closure");
        }

        let key_pair = (gate_id.to_owned(), stage.to_owned());
        if let Some(prev_prod) = stage_producers.get(&key_pair) {
            if prev_prod != producer {
                return Err("duplicate_producer_same_stage");
            }
            return Err("stage_rendered_twice");
        }
        stage_producers.insert(key_pair, producer.to_owned());

        if t_str(st, "indirect_receipt_dep").is_some_and(|s| !s.trim().is_empty()) {
            return Err("indirect_dependency_on_receipt");
        }

        let acc_str = t_str(st, "acceptance_class").unwrap_or("pass");
        let acceptance = match acc_str {
            "pass" => AcceptanceClass::Pass,
            "record" => AcceptanceClass::Record,
            "kill" => {
                let trig = t_str(st, "trigger_id").unwrap_or("").trim();
                let fb = t_str(st, "required_fallback_id").unwrap_or("").trim();
                if trig.is_empty() || fb.is_empty() {
                    return Err("impossible_branch_reachable_bead");
                }
                if t_str(st, "fallback_producer").is_some_and(|fp| fp.trim() == producer) {
                    return Err("fallback_without_independent_producer");
                }
                AcceptanceClass::Kill {
                    trigger_id: trig.to_owned(),
                    required_fallback_id: fb.to_owned(),
                }
            }
            "cond" => {
                let open_id = t_str(st, "open_id").unwrap_or("").trim();
                let fb = t_str(st, "default_fallback_id").unwrap_or("").trim();
                if !open_id.starts_with("OPEN-") || fb.is_empty() {
                    return Err("impossible_branch_reachable_bead");
                }
                AcceptanceClass::Cond {
                    open_id: open_id.to_owned(),
                    default_fallback_id: fb.to_owned(),
                }
            }
            _ => return Err("impossible_branch_reachable_bead"),
        };

        let sk = StageKey::new(gate_id, stage);
        stage_cadence_only.insert(sk.clone(), t_bool(st, "cadence_only"));
        stage_milestones.insert(sk.clone(), milestone.to_owned());

        let claim_kind = ClaimKind::parse(t_str(st, "claim_kind").unwrap_or("K")).unwrap_or(ClaimKind::K);
        let permitted_outcomes: BTreeSet<OutcomeKind> = t_str_vec(st, "permitted_outcomes")
            .iter()
            .filter_map(|s| match s.as_str() {
                "PASS" => Some(OutcomeKind::Pass),
                "FAIL" => Some(OutcomeKind::Fail),
                "NOT-RUN" => Some(OutcomeKind::NotRun),
                "KILL-TRIGGERED" => Some(OutcomeKind::KillTriggered),
                _ => None,
            })
            .collect();
        let permitted_not_run_reasons: BTreeSet<String> =
            t_str_vec(st, "permitted_not_run_reasons").into_iter().collect();
        let prerequisites: Vec<StageKey> = t_str_vec(st, "prerequisites")
            .iter()
            .map(|p| parse_stage_key(p))
            .collect();

        specs.push(GateStageSpec {
            gate_id: gate_id.to_owned(),
            stage: stage.to_owned(),
            aliases: gate_aliases.get(gate_id).cloned().unwrap_or_default(),
            milestone: milestone.to_owned(),
            acceptance,
            claim_kind,
            permitted_outcomes,
            permitted_not_run_reasons,
            not_run_preserves_prior_pass: t_bool(st, "not_run_preserves_prior_pass"),
            required_subject: t_str(st, "required_subject").unwrap_or("m0-candidate").to_owned(),
            required_scope: t_str(st, "required_scope").unwrap_or("m0/default").to_owned(),
            forbidden_scopes: t_str_vec(st, "forbidden_scopes").into_iter().collect(),
            prerequisites,
            allow_earlier_commit_equivalence: t_bool(st, "allow_earlier_commit_equivalence"),
        });
    }

    // Cross-stage prerequisite checks
    for spec in &specs {
        let self_key = StageKey::new(&spec.gate_id, &spec.stage);
        let self_rank = milestone_rank(&spec.milestone);
        for p in &spec.prerequisites {
            if p == &self_key {
                return Err("dlv_own_input");
            }
            if stage_cadence_only.get(p).copied().unwrap_or(false) {
                return Err("cadence_only_requirement");
            }
            if let Some(pm) = stage_milestones.get(p)
                && milestone_rank(pm) > self_rank
            {
                return Err("later_only_prerequisite");
            }
        }
    }

    let rev = j_str(cut_json, "registry_revision");
    let reg_dig = parse_digest_hex(j_str(cut_json, "registry_digest"));
    GateCatalogue::new(rev, reg_dig, specs).map_err(|_| "cycle_through_milestone")
}

fn parse_cut(cut_json: &JsonVal) -> (CandidateCut, Vec<FallbackEvidence>, Vec<OwnerDecisionEvidence>) {
    let required_stages: BTreeSet<StageKey> = match cut_json.get("required_stages") {
        Some(JsonVal::Array(arr)) => arr.iter().filter_map(JsonVal::as_str).map(parse_stage_key).collect(),
        _ => BTreeSet::new(),
    };
    let mut requested_scopes = BTreeMap::new();
    if let Some(JsonVal::Object(entries)) = cut_json.get("requested_scopes") {
        for (k, v) in entries {
            if let Some(s) = v.as_str() {
                requested_scopes.insert(parse_stage_key(k), s.to_owned());
            }
        }
    }
    let cut = CandidateCut {
        commit: j_str(cut_json, "commit").to_owned(),
        build_profile: j_str(cut_json, "build_profile").to_owned(),
        subject: j_str(cut_json, "subject").to_owned(),
        anchor_id: j_str(cut_json, "anchor_id").to_owned(),
        anchor_digest: parse_digest_hex(j_str(cut_json, "anchor_digest")),
        registry_digest: parse_digest_hex(j_str(cut_json, "registry_digest")),
        cut_seq: j_u64(cut_json, "cut_seq"),
        cut_unix_secs: j_i64(cut_json, "cut_unix_secs"),
        required_stages,
        requested_scopes,
        target_record_id: j_opt_str(cut_json, "target_record_id").map(str::to_owned),
    };

    let mut fallbacks = Vec::new();
    if let Some(JsonVal::Array(arr)) = cut_json.get("fallbacks") {
        for fb in arr {
            let mut prereqs = BTreeMap::new();
            if let Some(JsonVal::Object(pm)) = fb.get("prerequisite_witnesses") {
                for (k, v) in pm {
                    if let Some(ds) = v.as_str() {
                        prereqs.insert(parse_stage_key(k), parse_digest_hex(ds));
                    }
                }
            }
            fallbacks.push(FallbackEvidence {
                fallback_id: j_str(fb, "fallback_id").to_owned(),
                target_id: j_str(fb, "target_id").to_owned(),
                subject: j_str(fb, "subject").to_owned(),
                scope: j_str(fb, "scope").to_owned(),
                commit: j_str(fb, "commit").to_owned(),
                build_profile: j_str(fb, "build_profile").to_owned(),
                evidence_digest: parse_digest_hex(j_str(fb, "evidence_digest")),
                shipped_verified: j_bool(fb, "shipped_verified"),
                prerequisite_witnesses: prereqs,
            });
        }
    }

    let mut decisions = Vec::new();
    if let Some(JsonVal::Array(arr)) = cut_json.get("owner_decisions") {
        for od in arr {
            let expires_at = match od.get("expires_at_unix_secs") {
                Some(JsonVal::Number(s)) => s.parse().ok(),
                _ => None,
            };
            decisions.push(OwnerDecisionEvidence {
                open_id: j_str(od, "open_id").to_owned(),
                odr_id: j_str(od, "odr_id").to_owned(),
                approved_scope: j_str(od, "approved_scope").to_owned(),
                decided_at_unix_secs: j_i64(od, "decided_at_unix_secs"),
                expires_at_unix_secs: expires_at,
                superseded: j_bool(od, "superseded"),
                decision_digest: parse_digest_hex(j_str(od, "decision_digest")),
            });
        }
    }

    (cut, fallbacks, decisions)
}

fn parse_records(ndjson: &str) -> Vec<WitnessCandidate> {
    let mut out = Vec::new();
    for line in ndjson.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let v = parse_source_json(line.as_bytes()).expect("parse gtr/1 line");
        let outcome = match j_str(&v, "outcome") {
            "PASS" => WitnessOutcome::Pass,
            "FAIL" => WitnessOutcome::Fail { reason: j_str(&v, "outcome_reason").to_owned() },
            "NOT-RUN" => WitnessOutcome::NotRun { reason: j_str(&v, "outcome_reason").to_owned() },
            "KILL-TRIGGERED" => WitnessOutcome::KillTriggered { trigger_id: j_str(&v, "trigger_id").to_owned() },
            "INVALIDATED" => WitnessOutcome::Invalidated {
                target_record_id: j_opt_str(&v, "target_record_id").map(str::to_owned),
                reason: j_str(&v, "outcome_reason").to_owned(),
            },
            "WITHDRAWN" => WitnessOutcome::Withdrawn {
                target_record_id: j_opt_str(&v, "target_record_id").map(str::to_owned),
                reason: j_str(&v, "outcome_reason").to_owned(),
            },
            other => panic!("unexpected outcome `{other}`"),
        };
        let log_state = match j_str(&v, "log_status") {
            "valid" => LogValidationState::Valid {
                log_digest: parse_digest_hex(j_str(&v, "log_digest")),
                trace_digest: parse_digest_hex(j_str(&v, "trace_digest")),
            },
            "invalid" => LogValidationState::Invalid {
                violation_id: j_str(&v, "log_violation_id").to_owned(),
                detail: "seeded invalid log".into(),
            },
            _ => LogValidationState::Missing,
        };
        let mut prereqs = BTreeMap::new();
        if let Some(JsonVal::Object(pm)) = v.get("prerequisite_witnesses") {
            for (k, dv) in pm {
                if let Some(ds) = dv.as_str() {
                    prereqs.insert(parse_stage_key(k), parse_digest_hex(ds));
                }
            }
        }
        out.push(WitnessCandidate {
            record_id: j_str(&v, "record_id").to_owned(),
            seq: j_u64(&v, "seq"),
            recorded_at_unix_secs: j_i64(&v, "recorded_at_unix_secs"),
            gate_id: j_str(&v, "gate_id").to_owned(),
            stage: j_str(&v, "stage").to_owned(),
            commit: j_str(&v, "commit").to_owned(),
            build_profile: j_str(&v, "build_profile").to_owned(),
            subject: j_str(&v, "subject").to_owned(),
            scope: j_str(&v, "scope").to_owned(),
            registry_digest: parse_digest_hex(j_str(&v, "registry_digest")),
            anchor_id: j_str(&v, "anchor_id").to_owned(),
            anchor_digest: parse_digest_hex(j_str(&v, "anchor_digest")),
            witness_anchor_seq: j_u64(&v, "witness_anchor_seq"),
            claim_kind: ClaimKind::parse(j_str(&v, "claim_kind")).expect("claim_kind"),
            outcome,
            measured_denominators: j_u64(&v, "measured_denominators"),
            log_state,
            witness_digest: parse_digest_hex(j_str(&v, "witness_digest")),
            prerequisite_witnesses: prereqs,
            prerequisite_equivalences: BTreeMap::new(),
            equivalence_proof: None,
            owner_decision_id: j_opt_str(&v, "owner_decision_id").map(str::to_owned),
            pre_exclusion: j_opt_str(&v, "pre_exclusion").map(str::to_owned),
        });
    }
    out
}

fn evaluate_link_boundary(cut_json: &JsonVal) -> (bool, &'static str) {
    if let Some(lm) = cut_json.get("link_manifest")
        && let Some(JsonVal::Array(closure)) = lm.get("closure")
    {
        for item in closure {
            if let Some(s) = item.as_str()
                && (s.starts_with("fpline-coupon") || s.starts_with("fpline-lab"))
            {
                return (false, "coupon_in_production_closure");
            }
        }
    }
    (true, "link_boundary_clean")
}

fn report_to_json(case_id: &str, report: &GateEvaluationReport) -> JsonVal {
    let mut stage_entries: Vec<(String, JsonVal)> = Vec::new();
    for (k, ev) in &report.stages {
        let mut ex_codes: Vec<String> = ev.exclusions.iter().map(|e| e.reason.code_token()).collect();
        ex_codes.sort();
        let ex_arr = JsonVal::Array(ex_codes.into_iter().map(JsonVal::String).collect());
        let st_obj = JsonVal::Object(vec![
            (
                "branch".into(),
                ev.branch.as_ref().map_or(JsonVal::Null, |b| JsonVal::string(b.branch_name())),
            ),
            ("exclusion_codes".into(), ex_arr),
            (
                "missing_reason".into(),
                ev.missing_reason
                    .as_ref()
                    .map_or(JsonVal::Null, |m| JsonVal::string(m.code_token())),
            ),
            ("satisfied".into(), JsonVal::Bool(ev.satisfied)),
            (
                "selected_record_id".into(),
                ev.selected_record_id
                    .as_ref()
                    .map_or(JsonVal::Null, JsonVal::string),
            ),
        ]);
        stage_entries.push((k.display_key(), st_obj));
    }
    JsonVal::Object(vec![
        ("case_id".into(), JsonVal::string(case_id)),
        ("evaluation_kind".into(), JsonVal::string("gate_check")),
        ("overall_satisfied".into(), JsonVal::Bool(report.all_satisfied)),
        ("stages".into(), JsonVal::Object(stage_entries)),
    ])
}

fn run_single_case(cdir: &Path, case_id: &str) -> JsonVal {
    let gates_txt = fs::read_to_string(cdir.join("gates.toml")).expect("read gates.toml");
    let records_txt = fs::read_to_string(cdir.join("records.ndjson")).expect("read records.ndjson");
    let cut_bytes = fs::read(cdir.join("cut.json")).expect("read cut.json");
    let expected_bytes = fs::read(cdir.join("expected.json")).expect("read expected.json");

    let gates_doc = toml::parse(&gates_txt).unwrap_or_else(|e| panic!("{case_id} gates.toml: {e}"));
    let cut_json = parse_source_json(&cut_bytes).unwrap_or_else(|e| panic!("{case_id} cut.json: {e}"));
    let exp_json = parse_source_json(&expected_bytes).unwrap_or_else(|e| panic!("{case_id} expected.json: {e}"));
    let eval_kind = j_str(&exp_json, "evaluation_kind");

    match eval_kind {
        "import_validation" => match validate_and_build_catalogue(&gates_doc, &cut_json) {
            Ok(_) => JsonVal::Object(vec![
                ("case_id".into(), JsonVal::string(case_id)),
                ("evaluation_kind".into(), JsonVal::string("import_validation")),
                ("rule_id".into(), JsonVal::string("missed")),
                ("valid".into(), JsonVal::Bool(true)),
            ]),
            Err(rule) => JsonVal::Object(vec![
                ("case_id".into(), JsonVal::string(case_id)),
                ("evaluation_kind".into(), JsonVal::string("import_validation")),
                ("rule_id".into(), JsonVal::string(rule)),
                ("valid".into(), JsonVal::Bool(false)),
            ]),
        },
        "link_boundary" => {
            let (valid, rule) = evaluate_link_boundary(&cut_json);
            JsonVal::Object(vec![
                ("case_id".into(), JsonVal::string(case_id)),
                ("evaluation_kind".into(), JsonVal::string("link_boundary")),
                ("rule_id".into(), JsonVal::string(rule)),
                ("valid".into(), JsonVal::Bool(valid)),
            ])
        }
        "gate_check" => {
            let catalogue = validate_and_build_catalogue(&gates_doc, &cut_json)
                .unwrap_or_else(|r| panic!("{case_id}: unexpected import error `{r}` on gate_check case"));
            let (cut, fallbacks, decisions) = parse_cut(&cut_json);
            let records = parse_records(&records_txt);
            let report = evaluate_gates(&catalogue, &cut, &records, &fallbacks, &decisions)
                .unwrap_or_else(|e| panic!("{case_id}: evaluate_gates error: {e}"));
            report_to_json(case_id, &report)
        }
        other => panic!("{case_id}: unknown evaluation_kind `{other}`"),
    }
}

fn load_manifest_case_ids() -> Vec<String> {
    let bytes = fs::read(corpus_dir().join("manifest.json")).expect("read manifest.json");
    let v = parse_source_json(&bytes).expect("parse manifest.json");
    let Some(JsonVal::Array(arr)) = v.get("cases") else {
        panic!("manifest missing cases array");
    };
    arr.iter().map(|c| j_str(c, "case_id").to_owned()).collect()
}

#[test]
fn corpus_schema_valid_and_coverage_complete() {
    let dir = corpus_dir();
    let m_bytes = fs::read(dir.join("manifest.json")).expect("read manifest.json");
    let m = parse_source_json(&m_bytes).expect("parse manifest.json");
    assert_eq!(j_str(&m, "corpus_id"), "FIX-GATE-GATE-01");
    let case_ids = load_manifest_case_ids();
    assert_eq!(case_ids.len(), REQUIRED_CASE_COUNT);
    let uniq: BTreeSet<&str> = case_ids.iter().map(String::as_str).collect();
    assert_eq!(uniq.len(), REQUIRED_CASE_COUNT, "all 63 case IDs must be unique");

    for cid in &case_ids {
        let cdir = dir.join(cid);
        let gates_txt = fs::read_to_string(cdir.join("gates.toml")).expect("read gates.toml");
        let _ = toml::parse(&gates_txt).unwrap_or_else(|e| panic!("{cid} gates.toml invalid: {e}"));
        let _ = parse_source_json(&fs::read(cdir.join("cut.json")).unwrap()).expect("cut.json");
        let exp = parse_source_json(&fs::read(cdir.join("expected.json")).unwrap()).expect("expected.json");
        assert_eq!(j_str(&exp, "case_id"), cid);
        assert!(
            matches!(exp.get("plan_clauses"), Some(JsonVal::Array(a)) if !a.is_empty()),
            "{cid}: missing plan_clauses"
        );
        let cap = parse_source_json(&fs::read(cdir.join("capture.json")).unwrap()).expect("capture.json");
        assert_eq!(j_str(&cap, "schema"), "FMT-ORACLE-1");
    }
}

#[test]
fn digest_recompute_and_reviewer_not_author() {
    let dir = corpus_dir();
    let m_bytes = fs::read(dir.join("manifest.json")).expect("read manifest.json");
    let m = parse_source_json(&m_bytes).expect("parse manifest.json");
    let Some(JsonVal::Array(arr)) = m.get("cases") else {
        panic!("cases");
    };
    for entry in arr {
        let cid = j_str(entry, "case_id");
        let cdir = dir.join(cid);
        let exp_b = fs::read(cdir.join("expected.json")).unwrap();
        let cap_b = fs::read(cdir.join("capture.json")).unwrap();
        assert_eq!(j_str(entry, "expected_blake3"), blake3_prefixed(&exp_b), "{cid} expected_blake3");
        assert_eq!(j_str(entry, "capture_blake3"), blake3_prefixed(&cap_b), "{cid} capture_blake3");

        let cap = parse_source_json(&cap_b).unwrap();
        let author = j_str(&cap, "captured_by");
        let reviewer = j_str(&cap, "reviewer");
        let bd097_impl = j_str(&cap, "bd097_implementer");
        assert!(!author.is_empty());
        assert_ne!(author, bd097_impl, "{cid}: author must differ from BD-097 implementer");
        assert_ne!(author, reviewer, "{cid}: reviewer must differ from author");
    }
}

#[test]
fn all_63_seeded_cases_match_frozen_expected() {
    let dir = corpus_dir();
    let case_ids = load_manifest_case_ids();
    assert_eq!(case_ids.len(), REQUIRED_CASE_COUNT);

    for cid in &case_ids {
        let cdir = dir.join(cid);
        let observed = run_single_case(&cdir, cid);
        let exp_raw = parse_source_json(&fs::read(cdir.join("expected.json")).unwrap()).unwrap();
        let eval_kind = j_str(&exp_raw, "evaluation_kind");

        let expected_proj = if eval_kind == "gate_check" {
            JsonVal::Object(vec![
                ("case_id".into(), JsonVal::string(cid)),
                ("evaluation_kind".into(), JsonVal::string("gate_check")),
                ("overall_satisfied".into(), JsonVal::Bool(j_bool(&exp_raw, "overall_satisfied"))),
                ("stages".into(), exp_raw.get("stages").cloned().expect("stages")),
            ])
        } else {
            JsonVal::Object(vec![
                ("case_id".into(), JsonVal::string(cid)),
                ("evaluation_kind".into(), JsonVal::string(eval_kind)),
                ("rule_id".into(), JsonVal::string(j_str(&exp_raw, "rule_id"))),
                ("valid".into(), JsonVal::Bool(j_bool(&exp_raw, "valid"))),
            ])
        };

        let obs_s = String::from_utf8(encode_sorted_json(&observed).unwrap()).unwrap();
        let exp_s = String::from_utf8(encode_sorted_json(&expected_proj).unwrap()).unwrap();
        assert_eq!(obs_s, exp_s, "BD-304 mismatch for case `{cid}`");
    }
}

#[test]
fn property_records_permutation_and_unrelated_subject_invariance() {
    let dir = corpus_dir();
    let case_ids = load_manifest_case_ids();
    let mut tested_perm = 0usize;
    let mut tested_unrel = 0usize;

    for cid in &case_ids {
        let cdir = dir.join(cid);
        let exp_raw = parse_source_json(&fs::read(cdir.join("expected.json")).unwrap()).unwrap();
        if j_str(&exp_raw, "evaluation_kind") != "gate_check" {
            continue;
        }
        let gates_doc = toml::parse(&fs::read_to_string(cdir.join("gates.toml")).unwrap()).unwrap();
        let cut_json = parse_source_json(&fs::read(cdir.join("cut.json")).unwrap()).unwrap();
        let catalogue = validate_and_build_catalogue(&gates_doc, &cut_json).unwrap();
        let (cut, fallbacks, decisions) = parse_cut(&cut_json);
        let records = parse_records(&fs::read_to_string(cdir.join("records.ndjson")).unwrap());
        let base = evaluate_gates(&catalogue, &cut, &records, &fallbacks, &decisions).unwrap();

        // Property 1: Reversing records.ndjson order yields bit-identical report_digest & verdicts.
        if records.len() >= 2 {
            let mut rev = records.clone();
            rev.reverse();
            let rev_rep = evaluate_gates(&catalogue, &cut, &rev, &fallbacks, &decisions).unwrap();
            assert_eq!(base.report_digest, rev_rep.report_digest, "{cid}: permutation changed report_digest");
            assert_eq!(base.all_satisfied, rev_rep.all_satisfied, "{cid}: permutation changed overall verdict");
            tested_perm += 1;
        }

        // Property 2: Adding an unrelated-subject record leaves every stage's satisfaction & selected_record_id unchanged.
        let mut with_unrel = records.clone();
        if let Some(first_stage) = cut.required_stages.iter().next() {
            with_unrel.push(WitnessCandidate {
                record_id: "gtr_unrelated_noise_999".into(),
                seq: 99,
                recorded_at_unix_secs: cut.cut_unix_secs - 1,
                gate_id: first_stage.gate_id.clone(),
                stage: first_stage.stage.clone(),
                commit: cut.commit.clone(),
                build_profile: cut.build_profile.clone(),
                subject: "unrelated-noise-subject".into(),
                scope: "m0/default".into(),
                registry_digest: cut.registry_digest,
                anchor_id: cut.anchor_id.clone(),
                anchor_digest: cut.anchor_digest,
                witness_anchor_seq: 99,
                claim_kind: ClaimKind::K,
                outcome: WitnessOutcome::Pass,
                measured_denominators: 1,
                log_state: LogValidationState::Valid {
                    log_digest: hash(b"noise:log"),
                    trace_digest: hash(b"noise:trace"),
                },
                witness_digest: hash(b"noise:witness"),
                prerequisite_witnesses: BTreeMap::new(),
                prerequisite_equivalences: BTreeMap::new(),
                equivalence_proof: None,
                owner_decision_id: None,
                pre_exclusion: None,
            });
            let unrel_rep = evaluate_gates(&catalogue, &cut, &with_unrel, &fallbacks, &decisions).unwrap();
            assert_eq!(base.all_satisfied, unrel_rep.all_satisfied, "{cid}: unrelated subject flipped verdict");
            for (k, ev) in &base.stages {
                let uev = &unrel_rep.stages[k];
                assert_eq!(ev.satisfied, uev.satisfied, "{cid}/{}: unrelated subject flipped satisfied", k.display_key());
                assert_eq!(ev.selected_record_id, uev.selected_record_id, "{cid}/{}: unrelated subject flipped winner", k.display_key());
            }
            tested_unrel += 1;
        }
    }
    assert!(tested_perm >= 20, "expected >=20 multi-record cases tested for permutation invariance, got {tested_perm}");
    assert!(tested_unrel >= 40, "expected >=40 gate_check cases tested for unrelated-subject invariance, got {tested_unrel}");
}

#[test]
fn metamorphic_violation_removal_flips_verdict() {
    let dir = corpus_dir();

    // 1. Removing the V-01 invalid log in gtr_cites_invalid_log flips unsatisfied -> satisfied.
    let cdir = dir.join("gtr_cites_invalid_log");
    let gates_doc = toml::parse(&fs::read_to_string(cdir.join("gates.toml")).unwrap()).unwrap();
    let cut_json = parse_source_json(&fs::read(cdir.join("cut.json")).unwrap()).unwrap();
    let cat = validate_and_build_catalogue(&gates_doc, &cut_json).unwrap();
    let (cut, fb, dec) = parse_cut(&cut_json);
    let mut recs = parse_records(&fs::read_to_string(cdir.join("records.ndjson")).unwrap());
    assert!(!evaluate_gates(&cat, &cut, &recs, &fb, &dec).unwrap().all_satisfied);
    recs[0].log_state = LogValidationState::Valid {
        log_digest: hash(b"repaired:log"),
        trace_digest: hash(b"repaired:trace"),
    };
    assert!(evaluate_gates(&cat, &cut, &recs, &fb, &dec).unwrap().all_satisfied);

    // 2. Removing the orphan gate_id in orphan_id flips import validation Err -> Ok.
    let orphan_txt = fs::read_to_string(dir.join("orphan_id/gates.toml")).unwrap();
    let orphan_cut = parse_source_json(&fs::read(dir.join("orphan_id/cut.json")).unwrap()).unwrap();
    assert_eq!(
        validate_and_build_catalogue(&toml::parse(&orphan_txt).unwrap(), &orphan_cut).unwrap_err(),
        "orphan_id"
    );
    let repaired_txt = orphan_txt.replace("GATE-ORPHAN-99", "GATE-CORE-01");
    assert!(validate_and_build_catalogue(&toml::parse(&repaired_txt).unwrap(), &orphan_cut).is_ok());

    // 3. Removing fpline-coupon from coupon_link_in_production_closure flips link check false -> true.
    let link_txt = fs::read_to_string(dir.join("coupon_link_in_production_closure/cut.json")).unwrap();
    assert!(!evaluate_link_boundary(&parse_source_json(link_txt.as_bytes()).unwrap()).0);
    let repaired_link = link_txt.replace("\"fpline-coupon\",", "");
    assert!(evaluate_link_boundary(&parse_source_json(repaired_link.as_bytes()).unwrap()).0);
}

/// Compiled BD-304 evaluator probe invoked by `tests/e2e/bd304_gate_gate_01_corpus`.
#[test]
#[ignore = "compiled BD-304 probe invoked by tests/e2e/bd304_gate_gate_01_corpus"]
fn bd304_gate_corpus_probe() {
    let mode = std::env::var("FPLINE_BD304_CASE").unwrap_or_else(|_| "__all__".into());
    let dir = corpus_dir();
    if mode == "__selfcheck__" {
        let ids = load_manifest_case_ids();
        assert_eq!(ids.len(), REQUIRED_CASE_COUNT);
        println!("BD304_SELFCHECK\tOK\t{}", ids.len());
        return;
    }
    let ids = if mode == "__all__" {
        load_manifest_case_ids()
    } else {
        vec![mode]
    };
    for cid in ids {
        let res = run_single_case(&dir.join(&cid), &cid);
        let s = String::from_utf8(encode_sorted_json(&res).unwrap()).unwrap();
        println!("BD304_CASE\t{cid}\t{s}");
    }
}

#[test]
fn e2e_bd_304_gate_gate_01_corpus() {
    let root = repo_root();
    let out_log = scratch_file("e2e");
    let exe = std::env::current_exe().expect("current test binary");

    let mut cmd = Command::new("bash");
    cmd.arg(root.join("tests/e2e/bd304_gate_gate_01_corpus"))
        .arg(&out_log)
        .env("BD304_PROBE_BIN", &exe)
        .env("FPLINE_TESTLOG_OUT", &out_log);
    if let Ok(xb) = std::env::var("XTASK_BIN")
        && !xb.is_empty()
    {
        cmd.env("XTASK_BIN", xb);
    }

    let out = cmd.output().expect("run tests/e2e/bd304_gate_gate_01_corpus");
    assert!(
        out.status.success(),
        "bd304_gate_gate_01_corpus failed ({:?}):\nstdout={}\nstderr={}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    let raw = fs::read(&out_log).expect("read BD-304 testlog");
    let recs = decode_testlog(&raw).expect("decode canonical FMT-TESTLOG-1");
    // run.start + corpus.selfcheck + 63*(run + compare) + run.end = 129 records
    assert_eq!(recs.len(), 129, "expected 129 testlog records, got {}", recs.len());
    let _ = fs::remove_file(&out_log);
}
