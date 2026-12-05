//! Unit, metamorphic, golden, negative, and E2E-probe integration tests for the pure M0
//! production gate evaluator kernel (`BD-397`, `§51.10`, `fpline_registry::gate_eval`).
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::io::{self, Write};
use std::path::Path;
use std::process::{self, Command};
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_registry::gate_eval::{
    AcceptanceClass, CandidateCut, ClaimKind, EquivalenceProof, FallbackEvidence, GateCatalogue,
    GateStageSpec, LogValidationState, MissingReason, OutcomeKind, OwnerDecisionEvidence,
    SelectedBranch, StageKey, WitnessCandidate, WitnessOutcome, evaluate_gates,
};
use fpline_registry::{Digest, ErrorKind, hash};

const COMMIT_CURR: &str = "deadbeef0123456789abcdef0123456789abcdef";
const COMMIT_PREV: &str = "1111111111111111111111111111111111111111";
const PROFILE_M0: &str = "m0";
const SUBJECT_M0: &str = "m0-candidate";
const ANCHOR_ID: &str = "anc_0000000000000042";
const CUT_TS: i64 = 1_796_342_400; // 2026-12-04T00:00:00Z

fn reg_digest() -> Digest {
    hash(b"bd-397-pinned-gate-catalogue-v1")
}

fn anchor_digest() -> Digest {
    hash(b"bd-397-pinned-anchor-cut-42")
}

fn valid_log(tag: &str) -> LogValidationState {
    LogValidationState::Valid {
        log_digest: hash(format!("log:{tag}").as_bytes()),
        trace_digest: hash(format!("trace:{tag}").as_bytes()),
    }
}

fn build_m0_catalogue(alias_for_ka_rb_04: &str) -> GateCatalogue {
    let mut all_outcomes = BTreeSet::new();
    all_outcomes.insert(OutcomeKind::Pass);
    all_outcomes.insert(OutcomeKind::Fail);
    all_outcomes.insert(OutcomeKind::NotRun);

    let pass_only = BTreeSet::from([OutcomeKind::Pass]);
    let kill_outcomes = BTreeSet::from([OutcomeKind::Pass, OutcomeKind::KillTriggered]);
    let forbidden_prod = BTreeSet::from(["fixture-only".to_owned(), "synthetic-only".to_owned()]);

    let specs = vec![
        GateStageSpec {
            gate_id: "GATE-CORE-01".into(),
            stage: "m0".into(),
            aliases: BTreeSet::new(),
            milestone: "M0".into(),
            acceptance: AcceptanceClass::Pass,
            claim_kind: ClaimKind::D,
            permitted_outcomes: pass_only.clone(),
            permitted_not_run_reasons: BTreeSet::new(),
            not_run_preserves_prior_pass: false,
            required_subject: SUBJECT_M0.into(),
            required_scope: "m0/core".into(),
            forbidden_scopes: forbidden_prod.clone(),
            prerequisites: vec![],
            allow_earlier_commit_equivalence: true,
        },
        GateStageSpec {
            gate_id: "GATE-DATA-01".into(),
            stage: "catalogue".into(),
            aliases: BTreeSet::new(),
            milestone: "M0".into(),
            acceptance: AcceptanceClass::Pass,
            claim_kind: ClaimKind::D,
            permitted_outcomes: pass_only.clone(),
            permitted_not_run_reasons: BTreeSet::new(),
            not_run_preserves_prior_pass: false,
            required_subject: SUBJECT_M0.into(),
            required_scope: "m0/catalogue".into(),
            forbidden_scopes: forbidden_prod.clone(),
            prerequisites: vec![],
            allow_earlier_commit_equivalence: true,
        },
        GateStageSpec {
            gate_id: "GATE-DATA-01".into(),
            stage: "linkcheck.weekly".into(),
            aliases: BTreeSet::new(),
            milestone: "M0".into(),
            acceptance: AcceptanceClass::Record,
            claim_kind: ClaimKind::R,
            permitted_outcomes: all_outcomes.clone(),
            permitted_not_run_reasons: BTreeSet::from(["weekly window closed".into()]),
            not_run_preserves_prior_pass: false,
            required_subject: SUBJECT_M0.into(),
            required_scope: "m0/weekly".into(),
            forbidden_scopes: forbidden_prod.clone(),
            prerequisites: vec![StageKey::new("GATE-DATA-01", "catalogue")],
            allow_earlier_commit_equivalence: false,
        },
        GateStageSpec {
            gate_id: "KA-RB-04".into(),
            stage: "m0".into(),
            aliases: BTreeSet::from([alias_for_ka_rb_04.to_owned()]),
            milestone: "M0".into(),
            acceptance: AcceptanceClass::Record,
            claim_kind: ClaimKind::R,
            permitted_outcomes: all_outcomes,
            permitted_not_run_reasons: BTreeSet::from(["filing window closed".into()]),
            not_run_preserves_prior_pass: false,
            required_subject: SUBJECT_M0.into(),
            required_scope: "m0/census".into(),
            forbidden_scopes: forbidden_prod.clone(),
            prerequisites: vec![],
            allow_earlier_commit_equivalence: false,
        },
        GateStageSpec {
            gate_id: "KILL-FSQL".into(),
            stage: "m0".into(),
            aliases: BTreeSet::new(),
            milestone: "M0".into(),
            acceptance: AcceptanceClass::Kill {
                trigger_id: "TRIG-FSQL-REBUILD".into(),
                required_fallback_id: "FB-SEGMENTS-ONLY".into(),
            },
            claim_kind: ClaimKind::F,
            permitted_outcomes: kill_outcomes,
            permitted_not_run_reasons: BTreeSet::new(),
            not_run_preserves_prior_pass: false,
            required_subject: SUBJECT_M0.into(),
            required_scope: "m0/projection".into(),
            forbidden_scopes: forbidden_prod.clone(),
            prerequisites: vec![],
            allow_earlier_commit_equivalence: false,
        },
        GateStageSpec {
            gate_id: "GATE-OPEN-COND".into(),
            stage: "m0".into(),
            aliases: BTreeSet::new(),
            milestone: "M0".into(),
            acceptance: AcceptanceClass::Cond {
                open_id: "OPEN-001".into(),
                default_fallback_id: "FB-OPEN-001-DEFAULT".into(),
            },
            claim_kind: ClaimKind::D,
            permitted_outcomes: pass_only.clone(),
            permitted_not_run_reasons: BTreeSet::new(),
            not_run_preserves_prior_pass: false,
            required_subject: SUBJECT_M0.into(),
            required_scope: "m0/default".into(),
            forbidden_scopes: forbidden_prod.clone(),
            prerequisites: vec![],
            allow_earlier_commit_equivalence: false,
        },
        GateStageSpec {
            gate_id: "GATE-DLV-00".into(),
            stage: "m0".into(),
            aliases: BTreeSet::new(),
            milestone: "M0".into(),
            acceptance: AcceptanceClass::Pass,
            claim_kind: ClaimKind::K,
            permitted_outcomes: pass_only,
            permitted_not_run_reasons: BTreeSet::new(),
            not_run_preserves_prior_pass: false,
            required_subject: SUBJECT_M0.into(),
            required_scope: "m0/delivery".into(),
            forbidden_scopes: forbidden_prod,
            prerequisites: vec![
                StageKey::new("GATE-CORE-01", "m0"),
                StageKey::new("GATE-OPEN-COND", "m0"),
            ],
            allow_earlier_commit_equivalence: false,
        },
    ];

    GateCatalogue::new("gates-m0-rev1", reg_digest(), specs).expect("valid M0 gate catalogue")
}

fn base_cut(stages: &[(&str, &str)]) -> CandidateCut {
    CandidateCut {
        commit: COMMIT_CURR.into(),
        build_profile: PROFILE_M0.into(),
        subject: SUBJECT_M0.into(),
        anchor_id: ANCHOR_ID.into(),
        anchor_digest: anchor_digest(),
        registry_digest: reg_digest(),
        cut_seq: 100,
        cut_unix_secs: CUT_TS,
        required_stages: stages.iter().map(|(g, s)| StageKey::new(*g, *s)).collect(),
        requested_scopes: BTreeMap::new(),
        target_record_id: None,
    }
}

fn mk_witness(
    record_id: &str,
    seq: u64,
    gate_id: &str,
    stage: &str,
    scope: &str,
    claim_kind: ClaimKind,
    outcome: WitnessOutcome,
) -> WitnessCandidate {
    WitnessCandidate {
        record_id: record_id.into(),
        seq,
        recorded_at_unix_secs: CUT_TS - 3_600 + (seq as i64 * 10),
        gate_id: gate_id.into(),
        stage: stage.into(),
        commit: COMMIT_CURR.into(),
        build_profile: PROFILE_M0.into(),
        subject: SUBJECT_M0.into(),
        scope: scope.into(),
        registry_digest: reg_digest(),
        anchor_id: ANCHOR_ID.into(),
        anchor_digest: anchor_digest(),
        witness_anchor_seq: seq,
        claim_kind,
        outcome,
        measured_denominators: 0,
        log_state: valid_log(record_id),
        witness_digest: hash(format!("witness:{record_id}:{seq}").as_bytes()),
        prerequisite_witnesses: BTreeMap::new(),
        prerequisite_equivalences: BTreeMap::new(),
        equivalence_proof: None,
        owner_decision_id: None,
        pre_exclusion: None,
    }
}

fn mk_fallback(fallback_id: &str, target_id: &str, scope: &str) -> FallbackEvidence {
    FallbackEvidence {
        fallback_id: fallback_id.into(),
        target_id: target_id.into(),
        subject: SUBJECT_M0.into(),
        scope: scope.into(),
        commit: COMMIT_CURR.into(),
        build_profile: PROFILE_M0.into(),
        evidence_digest: hash(format!("fallback:{fallback_id}:{target_id}").as_bytes()),
        shipped_verified: true,
        prerequisite_witnesses: BTreeMap::new(),
    }
}

/// Evaluate one named BD-397 scenario and return `(requirement, outcome_token, branch_or_missing, selected_or_empty, digest_hex)`.
fn eval_named_case(case: &str) -> Result<(String, String, String, String, String), String> {
    let cat = build_m0_catalogue("KA-MEAS-02");
    match case {
        // ---- Four acceptance-class truth-table cases ----
        "pass.pass" => {
            let w = mk_witness("gtr_pass_1", 1, "GATE-CORE-01", "m0", "m0/core", ClaimKind::D, WitnessOutcome::Pass);
            let rep = evaluate_gates(&cat, &base_cut(&[("GATE-CORE-01", "m0")]), &[w], &[], &[]).map_err(|e| e.to_string())?;
            let ev = &rep.stages[&StageKey::new("GATE-CORE-01", "m0")];
            Ok(fmt_eval(ev, rep.report_digest))
        }
        "pass.fail" => {
            let w1 = mk_witness("gtr_pass_1", 1, "GATE-CORE-01", "m0", "m0/core", ClaimKind::D, WitnessOutcome::Pass);
            let w2 = mk_witness("gtr_fail_2", 2, "GATE-CORE-01", "m0", "m0/core", ClaimKind::D, WitnessOutcome::Fail { reason: "regression".into() });
            let rep = evaluate_gates(&cat, &base_cut(&[("GATE-CORE-01", "m0")]), &[w1, w2], &[], &[]).map_err(|e| e.to_string())?;
            let ev = &rep.stages[&StageKey::new("GATE-CORE-01", "m0")];
            Ok(fmt_eval(ev, rep.report_digest))
        }
        "pass.not_run" => {
            let w = mk_witness("gtr_nr_1", 1, "GATE-CORE-01", "m0", "m0/core", ClaimKind::D, WitnessOutcome::NotRun { reason: "skipped".into() });
            let rep = evaluate_gates(&cat, &base_cut(&[("GATE-CORE-01", "m0")]), &[w], &[], &[]).map_err(|e| e.to_string())?;
            let ev = &rep.stages[&StageKey::new("GATE-CORE-01", "m0")];
            Ok(fmt_eval(ev, rep.report_digest))
        }
        "record.pass" => {
            let mut w = mk_witness("gtr_rec_p", 1, "KA-RB-04", "m0", "m0/census", ClaimKind::R, WitnessOutcome::Pass);
            w.measured_denominators = 112;
            let rep = evaluate_gates(&cat, &base_cut(&[("KA-RB-04", "m0")]), &[w], &[], &[]).map_err(|e| e.to_string())?;
            let ev = &rep.stages[&StageKey::new("KA-RB-04", "m0")];
            Ok(fmt_eval(ev, rep.report_digest))
        }
        "record.fail_measured" => {
            let mut w = mk_witness("gtr_rec_f", 1, "KA-RB-04", "m0", "m0/census", ClaimKind::R, WitnessOutcome::Fail { reason: "measured adverse delta".into() });
            w.measured_denominators = 112;
            let rep = evaluate_gates(&cat, &base_cut(&[("KA-RB-04", "m0")]), &[w], &[], &[]).map_err(|e| e.to_string())?;
            let ev = &rep.stages[&StageKey::new("KA-RB-04", "m0")];
            Ok(fmt_eval(ev, rep.report_digest))
        }
        "record.not_run_reasoned" => {
            let mut w = mk_witness("gtr_rec_nr", 1, "KA-RB-04", "m0", "m0/census", ClaimKind::R, WitnessOutcome::NotRun { reason: "filing window closed".into() });
            w.measured_denominators = 40;
            let rep = evaluate_gates(&cat, &base_cut(&[("KA-RB-04", "m0")]), &[w], &[], &[]).map_err(|e| e.to_string())?;
            let ev = &rep.stages[&StageKey::new("KA-RB-04", "m0")];
            Ok(fmt_eval(ev, rep.report_digest))
        }
        "record.missing_denom" => {
            let w = mk_witness("gtr_rec_zero", 1, "KA-RB-04", "m0", "m0/census", ClaimKind::R, WitnessOutcome::Pass);
            let rep = evaluate_gates(&cat, &base_cut(&[("KA-RB-04", "m0")]), &[w], &[], &[]).map_err(|e| e.to_string())?;
            let ev = &rep.stages[&StageKey::new("KA-RB-04", "m0")];
            Ok(fmt_eval(ev, rep.report_digest))
        }
        "kill.pass" => {
            let w = mk_witness("gtr_kill_p", 1, "KILL-FSQL", "m0", "m0/projection", ClaimKind::F, WitnessOutcome::Pass);
            let rep = evaluate_gates(&cat, &base_cut(&[("KILL-FSQL", "m0")]), &[w], &[], &[]).map_err(|e| e.to_string())?;
            let ev = &rep.stages[&StageKey::new("KILL-FSQL", "m0")];
            Ok(fmt_eval(ev, rep.report_digest))
        }
        "kill.fallback" => {
            let w = mk_witness(
                "gtr_kill_trig", 2, "KILL-FSQL", "m0", "m0/projection", ClaimKind::F,
                WitnessOutcome::KillTriggered { trigger_id: "TRIG-FSQL-REBUILD".into() },
            );
            let fb = mk_fallback("FB-SEGMENTS-ONLY", "KILL-FSQL", "m0/projection");
            let rep = evaluate_gates(&cat, &base_cut(&[("KILL-FSQL", "m0")]), &[w], &[fb], &[]).map_err(|e| e.to_string())?;
            let ev = &rep.stages[&StageKey::new("KILL-FSQL", "m0")];
            Ok(fmt_eval(ev, rep.report_digest))
        }
        "kill.fallback_missing" => {
            let w = mk_witness(
                "gtr_kill_trig", 2, "KILL-FSQL", "m0", "m0/projection", ClaimKind::F,
                WitnessOutcome::KillTriggered { trigger_id: "TRIG-FSQL-REBUILD".into() },
            );
            let rep = evaluate_gates(&cat, &base_cut(&[("KILL-FSQL", "m0")]), &[w], &[], &[]).map_err(|e| e.to_string())?;
            let ev = &rep.stages[&StageKey::new("KILL-FSQL", "m0")];
            Ok(fmt_eval(ev, rep.report_digest))
        }
        "cond.default" | "owner.default" => {
            let fb = mk_fallback("FB-OPEN-001-DEFAULT", "OPEN-001", "m0/default");
            let rep = evaluate_gates(&cat, &base_cut(&[("GATE-OPEN-COND", "m0")]), &[], &[fb], &[]).map_err(|e| e.to_string())?;
            let ev = &rep.stages[&StageKey::new("GATE-OPEN-COND", "m0")];
            Ok(fmt_eval(ev, rep.report_digest))
        }
        "cond.approved" | "owner.approved" => {
            let dec = OwnerDecisionEvidence {
                open_id: "OPEN-001".into(),
                odr_id: "odr_open001_active".into(),
                approved_scope: "m0/owner-approved".into(),
                decided_at_unix_secs: CUT_TS - 86_400,
                expires_at_unix_secs: Some(CUT_TS + 86_400 * 30),
                superseded: false,
                decision_digest: hash(b"odr:open-001:active"),
            };
            let mut w = mk_witness("gtr_cond_ok", 5, "GATE-OPEN-COND", "m0", "m0/owner-approved", ClaimKind::D, WitnessOutcome::Pass);
            w.owner_decision_id = Some("odr_open001_active".into());
            let mut cut = base_cut(&[("GATE-OPEN-COND", "m0")]);
            cut.requested_scopes.insert(StageKey::new("GATE-OPEN-COND", "m0"), "m0/owner-approved".into());
            let rep = evaluate_gates(&cat, &cut, &[w], &[], &[dec]).map_err(|e| e.to_string())?;
            let ev = &rep.stages[&StageKey::new("GATE-OPEN-COND", "m0")];
            Ok(fmt_eval(ev, rep.report_digest))
        }
        "cond.expired" | "owner.expired" => {
            let dec = OwnerDecisionEvidence {
                open_id: "OPEN-001".into(),
                odr_id: "odr_open001_expired".into(),
                approved_scope: "m0/owner-approved".into(),
                decided_at_unix_secs: CUT_TS - 86_400 * 60,
                expires_at_unix_secs: Some(CUT_TS - 86_400),
                superseded: false,
                decision_digest: hash(b"odr:open-001:expired"),
            };
            let mut w = mk_witness("gtr_cond_stale", 5, "GATE-OPEN-COND", "m0", "m0/owner-approved", ClaimKind::D, WitnessOutcome::Pass);
            w.owner_decision_id = Some("odr_open001_expired".into());
            let mut cut = base_cut(&[("GATE-OPEN-COND", "m0")]);
            cut.requested_scopes.insert(StageKey::new("GATE-OPEN-COND", "m0"), "m0/owner-approved".into());
            let rep = evaluate_gates(&cat, &cut, &[w], &[], &[dec]).map_err(|e| e.to_string())?;
            let ev = &rep.stages[&StageKey::new("GATE-OPEN-COND", "m0")];
            Ok(fmt_eval(ev, rep.report_digest))
        }
        // ---- Two-stage GATE-DATA-01 ----
        "gate_data_01.catalogue" | "gate_data_01.linkcheck.weekly" => {
            let w_cat = mk_witness("gtr_data01_cat", 10, "GATE-DATA-01", "catalogue", "m0/catalogue", ClaimKind::D, WitnessOutcome::Pass);
            let mut w_wk = mk_witness("gtr_data01_wk", 11, "GATE-DATA-01", "linkcheck.weekly", "m0/weekly", ClaimKind::R, WitnessOutcome::Pass);
            w_wk.measured_denominators = 18;
            w_wk.prerequisite_witnesses.insert(StageKey::new("GATE-DATA-01", "catalogue"), w_cat.witness_digest);
            let rep = evaluate_gates(
                &cat,
                &base_cut(&[("GATE-DATA-01", "catalogue"), ("GATE-DATA-01", "linkcheck.weekly")]),
                &[w_cat, w_wk],
                &[],
                &[],
            )
            .map_err(|e| e.to_string())?;
            let stage = if case.ends_with("catalogue") { "catalogue" } else { "linkcheck.weekly" };
            let ev = &rep.stages[&StageKey::new("GATE-DATA-01", stage)];
            Ok(fmt_eval(ev, rep.report_digest))
        }
        // ---- Metamorphic probes ----
        "meta.permute" => {
            let w1 = mk_witness("gtr_c1", 1, "GATE-CORE-01", "m0", "m0/core", ClaimKind::D, WitnessOutcome::Pass);
            let w2 = mk_witness("gtr_c2", 2, "GATE-DATA-01", "catalogue", "m0/catalogue", ClaimKind::D, WitnessOutcome::Pass);
            let mut w3 = mk_witness("gtr_c3", 3, "GATE-DATA-01", "linkcheck.weekly", "m0/weekly", ClaimKind::R, WitnessOutcome::Pass);
            w3.measured_denominators = 18;
            w3.prerequisite_witnesses.insert(StageKey::new("GATE-DATA-01", "catalogue"), w2.witness_digest);
            let cut = base_cut(&[("GATE-CORE-01", "m0"), ("GATE-DATA-01", "catalogue"), ("GATE-DATA-01", "linkcheck.weekly")]);
            let r_fwd = evaluate_gates(&cat, &cut, &[w1.clone(), w2.clone(), w3.clone()], &[], &[]).map_err(|e| e.to_string())?;
            let r_rev = evaluate_gates(&cat, &cut, &[w3, w1, w2], &[], &[]).map_err(|e| e.to_string())?;
            let equal = r_fwd == r_rev;
            Ok(("meta".into(), if equal { "equal" } else { "diverged" }.into(), "permute".into(), r_fwd.report_digest.to_hex(), r_rev.report_digest.to_hex()))
        }
        "meta.narrower_sibling" => {
            let w_ok = mk_witness("gtr_core_ok", 1, "GATE-CORE-01", "m0", "m0/core", ClaimKind::D, WitnessOutcome::Pass);
            let mut w_narrow = mk_witness("gtr_core_narrow_fail", 2, "GATE-CORE-01", "m0", "m0/core/subset", ClaimKind::D, WitnessOutcome::Fail { reason: "narrow fail".into() });
            w_narrow.scope = "m0/core/subset".into();
            let mut w_sibling = mk_witness("gtr_core_sib_inv", 3, "GATE-CORE-01", "m0", "m0/core", ClaimKind::D, WitnessOutcome::Invalidated { target_record_id: None, reason: "sibling inv".into() });
            w_sibling.subject = "sibling-candidate".into();
            let rep = evaluate_gates(&cat, &base_cut(&[("GATE-CORE-01", "m0")]), &[w_ok, w_narrow, w_sibling], &[], &[]).map_err(|e| e.to_string())?;
            let ev = &rep.stages[&StageKey::new("GATE-CORE-01", "m0")];
            Ok(fmt_eval(ev, rep.report_digest))
        }
        "meta.invalidation" => {
            let w_cat = mk_witness("gtr_cat_1", 1, "GATE-DATA-01", "catalogue", "m0/catalogue", ClaimKind::D, WitnessOutcome::Pass);
            let w_inv = mk_witness("gtr_cat_inv_2", 2, "GATE-DATA-01", "catalogue", "m0/catalogue", ClaimKind::D, WitnessOutcome::Invalidated { target_record_id: None, reason: "source updated".into() });
            let mut w_wk = mk_witness("gtr_wk_3", 3, "GATE-DATA-01", "linkcheck.weekly", "m0/weekly", ClaimKind::R, WitnessOutcome::Pass);
            w_wk.measured_denominators = 18;
            w_wk.prerequisite_witnesses.insert(StageKey::new("GATE-DATA-01", "catalogue"), w_cat.witness_digest);
            let rep = evaluate_gates(&cat, &base_cut(&[("GATE-DATA-01", "linkcheck.weekly")]), &[w_cat, w_inv, w_wk], &[], &[]).map_err(|e| e.to_string())?;
            let ev = &rep.stages[&StageKey::new("GATE-DATA-01", "linkcheck.weekly")];
            Ok(fmt_eval(ev, rep.report_digest))
        }
        "meta.alias" => {
            let mut w = mk_witness("gtr_alias_1", 1, "KA-MEAS-02", "m0", "m0/census", ClaimKind::R, WitnessOutcome::Pass);
            w.measured_denominators = 95;
            let r1 = evaluate_gates(&cat, &base_cut(&[("KA-MEAS-02", "m0")]), std::slice::from_ref(&w), &[], &[]).map_err(|e| e.to_string())?;
            let cat2 = build_m0_catalogue("KA-CENSUS-LEGACY");
            w.gate_id = "KA-CENSUS-LEGACY".into();
            let r2 = evaluate_gates(&cat2, &base_cut(&[("KA-CENSUS-LEGACY", "m0")]), &[w], &[], &[]).map_err(|e| e.to_string())?;
            let ev1 = &r1.stages[&StageKey::new("KA-RB-04", "m0")];
            let ev2 = &r2.stages[&StageKey::new("KA-RB-04", "m0")];
            let same = ev1 == ev2 && ev1.gate_id == "KA-RB-04";
            Ok(("record".into(), if same { "canonical_equal" } else { "diverged" }.into(), ev1.gate_id.clone(), ev1.selected_record_id.clone().unwrap_or_default(), r1.report_digest.to_hex()))
        }
        // ---- Negative controls ----
        "negative.self_witness" => {
            let w = mk_witness("gtr_dlv_self", 10, "GATE-CORE-01", "m0", "m0/core", ClaimKind::D, WitnessOutcome::Pass);
            let mut cut = base_cut(&[("GATE-CORE-01", "m0")]);
            cut.target_record_id = Some("gtr_dlv_self".into());
            let rep = evaluate_gates(&cat, &cut, &[w], &[], &[]).map_err(|e| e.to_string())?;
            let ev = &rep.stages[&StageKey::new("GATE-CORE-01", "m0")];
            Ok(fmt_eval(ev, rep.report_digest))
        }
        "negative.unrelated_subject" => {
            let w = mk_witness("gtr_other_1", 1, "GATE-CORE-01", "m0", "m0/core", ClaimKind::D, WitnessOutcome::Pass);
            let mut cut = base_cut(&[("GATE-CORE-01", "m0")]);
            cut.subject = "unrelated-subject".into();
            let rep = evaluate_gates(&cat, &cut, &[w], &[], &[]).map_err(|e| e.to_string())?;
            let ev = &rep.stages[&StageKey::new("GATE-CORE-01", "m0")];
            Ok(fmt_eval(ev, rep.report_digest))
        }
        "negative.forbidden_scope" => {
            let w = mk_witness("gtr_forb_1", 1, "GATE-CORE-01", "m0", "fixture-only", ClaimKind::D, WitnessOutcome::Pass);
            let rep = evaluate_gates(&cat, &base_cut(&[("GATE-CORE-01", "m0")]), &[w], &[], &[]).map_err(|e| e.to_string())?;
            let ev = &rep.stages[&StageKey::new("GATE-CORE-01", "m0")];
            Ok(fmt_eval(ev, rep.report_digest))
        }
        "negative.stale_closure" => eval_named_case("owner.expired"),
        "negative.invalid_log" => {
            let mut w = mk_witness("gtr_badlog_1", 1, "GATE-CORE-01", "m0", "m0/core", ClaimKind::D, WitnessOutcome::Pass);
            w.log_state = LogValidationState::Invalid {
                violation_id: "V-04".into(),
                detail: "NDJSON trace digest mismatch".into(),
            };
            let rep = evaluate_gates(&cat, &base_cut(&[("GATE-CORE-01", "m0")]), &[w], &[], &[]).map_err(|e| e.to_string())?;
            let ev = &rep.stages[&StageKey::new("GATE-CORE-01", "m0")];
            Ok(fmt_eval(ev, rep.report_digest))
        }
        "negative.missing_stage" => {
            let rep = evaluate_gates(&cat, &base_cut(&[("GATE-NONEXISTENT-99", "m0")]), &[], &[], &[]).map_err(|e| e.to_string())?;
            let ev = &rep.stages[&StageKey::new("GATE-NONEXISTENT-99", "m0")];
            Ok(fmt_eval(ev, rep.report_digest))
        }
        _ => Err(format!("unknown BD-397 case '{case}'")),
    }
}

fn fmt_eval(
    ev: &fpline_registry::gate_eval::StageEvaluation,
    report_digest: Digest,
) -> (String, String, String, String, String) {
    let status = if ev.satisfied { "satisfied" } else { "unsatisfied" }.to_owned();
    let detail = if let Some(ref b) = ev.branch {
        b.branch_name().to_owned()
    } else {
        ev.missing_reason
            .as_ref()
            .map_or_else(|| "none".into(), MissingReason::code_token)
    };
    let selected = ev.selected_record_id.clone().unwrap_or_default();
    (ev.requirement.clone(), status, detail, selected, report_digest.to_hex())
}

#[test]
fn unit_truth_table_covers_all_four_acceptance_classes_and_prerequisites() {
    // Independent truth table: (case_name, expected_requirement, expected_status, expected_branch_or_missing)
    let truth_table: &[(&str, &str, &str, &str)] = &[
        ("pass.pass", "pass", "satisfied", "pass"),
        ("pass.fail", "pass", "unsatisfied", "superseded_by_failure"),
        ("pass.not_run", "pass", "unsatisfied", "outcome_not_permitted"),
        ("record.pass", "record", "satisfied", "record"),
        ("record.fail_measured", "record", "satisfied", "record"),
        ("record.not_run_reasoned", "record", "satisfied", "record"),
        ("record.missing_denom", "record", "unsatisfied", "missing_measured_denominators"),
        ("kill.pass", "kill", "satisfied", "pass"),
        ("kill.fallback", "kill", "satisfied", "kill_fallback"),
        ("kill.fallback_missing", "kill", "unsatisfied", "fallback_evidence_missing"),
        ("cond.default", "cond:OPEN-001", "satisfied", "owner_default_fallback"),
        ("cond.approved", "cond:OPEN-001", "satisfied", "owner_approved_pass"),
        ("cond.expired", "cond:OPEN-001", "unsatisfied", "stale_closure"),
    ];

    for &(case, exp_req, exp_status, exp_detail) in truth_table {
        let (req, status, detail, _, _) = eval_named_case(case).expect("truth table case evaluates");
        assert_eq!(req, exp_req, "case {case}: requirement");
        assert_eq!(status, exp_status, "case {case}: status");
        assert_eq!(detail, exp_detail, "case {case}: branch/missing");
    }

    // Earlier-commit equivalence retains independent timestamp vs rejected without equivalence.
    let cat = build_m0_catalogue("KA-MEAS-02");
    let earlier_ts = CUT_TS - 86_400 * 7;
    let mut w_prev = mk_witness("gtr_prev_1", 1, "GATE-CORE-01", "m0", "m0/core", ClaimKind::D, WitnessOutcome::Pass);
    w_prev.commit = COMMIT_PREV.into();
    w_prev.recorded_at_unix_secs = earlier_ts;
    let rep_no_eq = evaluate_gates(&cat, &base_cut(&[("GATE-CORE-01", "m0")]), std::slice::from_ref(&w_prev), &[], &[]).unwrap();
    assert!(!rep_no_eq.all_satisfied);
    assert_eq!(
        rep_no_eq.stages[&StageKey::new("GATE-CORE-01", "m0")].missing_reason,
        Some(MissingReason::EarlierCommitWithoutEquivalence)
    );

    w_prev.equivalence_proof = Some(EquivalenceProof {
        for_commit: COMMIT_CURR.into(),
        covered_scope: "m0/core".into(),
        proof_digest: hash(b"equiv:prev-to-curr:m0/core"),
    });
    let rep_eq = evaluate_gates(&cat, &base_cut(&[("GATE-CORE-01", "m0")]), &[w_prev], &[], &[]).unwrap();
    assert!(rep_eq.all_satisfied);
    let ev_eq = &rep_eq.stages[&StageKey::new("GATE-CORE-01", "m0")];
    assert_eq!(ev_eq.selected_recorded_at_unix_secs, Some(earlier_ts), "earlier receipt timestamp must be retained");
    assert_eq!(ev_eq.witness_digests.len(), 4, "must include witness + log + trace + equivalence proof digests");

    // Unchanged vs substituted prerequisite witnesses on GATE-DLV-00 (depends on GATE-CORE-01 + GATE-OPEN-COND).
    let w_core = mk_witness("gtr_core_1", 1, "GATE-CORE-01", "m0", "m0/core", ClaimKind::D, WitnessOutcome::Pass);
    let fb_open = mk_fallback("FB-OPEN-001-DEFAULT", "OPEN-001", "m0/default");
    let mut w_dlv = mk_witness("gtr_dlv_1", 5, "GATE-DLV-00", "m0", "m0/delivery", ClaimKind::K, WitnessOutcome::Pass);
    w_dlv.prerequisite_witnesses.insert(StageKey::new("GATE-CORE-01", "m0"), w_core.witness_digest);
    w_dlv.prerequisite_witnesses.insert(StageKey::new("GATE-OPEN-COND", "m0"), fb_open.evidence_digest);
    let rep_ok = evaluate_gates(&cat, &base_cut(&[("GATE-DLV-00", "m0")]), &[w_core.clone(), w_dlv.clone()], std::slice::from_ref(&fb_open), &[]).unwrap();
    assert!(rep_ok.all_satisfied);

    // Substituting a newer GATE-CORE-01 witness digest invalidates GATE-DLV-00 until re-run!
    let w_core_v2 = mk_witness("gtr_core_2", 6, "GATE-CORE-01", "m0", "m0/core", ClaimKind::D, WitnessOutcome::Pass);
    let rep_stale = evaluate_gates(&cat, &base_cut(&[("GATE-DLV-00", "m0")]), &[w_core, w_core_v2, w_dlv], &[fb_open], &[]).unwrap();
    assert!(!rep_stale.all_satisfied);
    assert!(matches!(
        rep_stale.stages[&StageKey::new("GATE-DLV-00", "m0")].missing_reason,
        Some(MissingReason::StalePrerequisite { .. })
    ));

    // INV-COUP-03: wrong ClaimKind cannot satisfy a stage.
    let w_wrong_kind = mk_witness("gtr_wrong_kind", 1, "GATE-CORE-01", "m0", "m0/core", ClaimKind::F, WitnessOutcome::Pass);
    let rep_kind = evaluate_gates(&cat, &base_cut(&[("GATE-CORE-01", "m0")]), &[w_wrong_kind], &[], &[]).unwrap();
    assert!(!rep_kind.all_satisfied);
    assert_eq!(
        rep_kind.stages[&StageKey::new("GATE-CORE-01", "m0")].missing_reason,
        Some(MissingReason::ClaimKindMismatch)
    );
}

#[test]
fn metamorphic_invariants_golden_two_stage_and_negative_controls() {
    let cat = build_m0_catalogue("KA-MEAS-02");
    assert_eq!(cat.list_stages(Some("M0")).len(), 7);
    assert_eq!(cat.show_stage("KA-MEAS-02", "m0").unwrap().gate_id, "KA-RB-04");

    // Golden two-stage GATE-DATA-01 (`catalogue` + `linkcheck.weekly`)
    let (req_c, st_c, br_c, sel_c, _) = eval_named_case("gate_data_01.catalogue").unwrap();
    assert_eq!((req_c.as_str(), st_c.as_str(), br_c.as_str(), sel_c.as_str()), ("pass", "satisfied", "pass", "gtr_data01_cat"));
    let (req_w, st_w, br_w, sel_w, _) = eval_named_case("gate_data_01.linkcheck.weekly").unwrap();
    assert_eq!((req_w.as_str(), st_w.as_str(), br_w.as_str(), sel_w.as_str()), ("record", "satisfied", "record", "gtr_data01_wk"));

    // Metamorphic checks
    let (_, perm_status, _, d1, d2) = eval_named_case("meta.permute").unwrap();
    assert_eq!(perm_status, "equal");
    assert_eq!(d1, d2);

    let (_, ns_status, ns_branch, ns_sel, _) = eval_named_case("meta.narrower_sibling").unwrap();
    assert_eq!((ns_status.as_str(), ns_branch.as_str(), ns_sel.as_str()), ("satisfied", "pass", "gtr_core_ok"));

    let (_, inv_status, inv_reason, _, _) = eval_named_case("meta.invalidation").unwrap();
    assert_eq!((inv_status.as_str(), inv_reason.as_str()), ("unsatisfied", "stale_prerequisite"));

    let (_, alias_status, alias_gate, _, _) = eval_named_case("meta.alias").unwrap();
    assert_eq!((alias_status.as_str(), alias_gate.as_str()), ("canonical_equal", "KA-RB-04"));

    // Negative controls (exact missing reason tokens including `log_invalid:V-04` and `missing_stage`).
    for &(case, expected_reason) in &[
        ("negative.self_witness", "self_witness"),
        ("negative.unrelated_subject", "unrelated_subject"),
        ("negative.forbidden_scope", "forbidden_scope"),
        ("negative.stale_closure", "stale_closure"),
        ("negative.invalid_log", "log_invalid:V-04"),
        ("negative.missing_stage", "missing_stage"),
    ] {
        let (_, status, reason, sel, _) = eval_named_case(case).unwrap();
        assert_eq!(status, "unsatisfied", "negative case {case} must not be satisfied");
        assert_eq!(reason, expected_reason, "negative case {case} missing reason");
        assert!(sel.is_empty(), "negative case {case} must not select a witness");
    }

    // Expired owner decision with verified default fallback falls back cleanly AND invalidates dependent
    // stages pinned to the old approved-scope PASS!
    let exp_dec = OwnerDecisionEvidence {
        open_id: "OPEN-001".into(),
        odr_id: "odr_open001_exp".into(),
        approved_scope: "m0/owner-approved".into(),
        decided_at_unix_secs: CUT_TS - 86_400 * 60,
        expires_at_unix_secs: Some(CUT_TS - 86_400),
        superseded: false,
        decision_digest: hash(b"odr:exp"),
    };
    let mut w_old_app = mk_witness("gtr_old_app", 2, "GATE-OPEN-COND", "m0", "m0/owner-approved", ClaimKind::D, WitnessOutcome::Pass);
    w_old_app.owner_decision_id = Some("odr_open001_exp".into());
    let w_core = mk_witness("gtr_core_1", 1, "GATE-CORE-01", "m0", "m0/core", ClaimKind::D, WitnessOutcome::Pass);
    let mut w_dlv_old = mk_witness("gtr_dlv_old", 3, "GATE-DLV-00", "m0", "m0/delivery", ClaimKind::K, WitnessOutcome::Pass);
    w_dlv_old.prerequisite_witnesses.insert(StageKey::new("GATE-CORE-01", "m0"), w_core.witness_digest);
    w_dlv_old.prerequisite_witnesses.insert(StageKey::new("GATE-OPEN-COND", "m0"), w_old_app.witness_digest);
    let fb_default = mk_fallback("FB-OPEN-001-DEFAULT", "OPEN-001", "m0/default");

    let rep_fb = evaluate_gates(
        &cat,
        &base_cut(&[("GATE-OPEN-COND", "m0"), ("GATE-DLV-00", "m0")]),
        &[w_core, w_old_app, w_dlv_old],
        &[fb_default],
        &[exp_dec],
    )
    .unwrap();
    assert!(matches!(
        rep_fb.stages[&StageKey::new("GATE-OPEN-COND", "m0")].branch,
        Some(SelectedBranch::OwnerDefaultFallback { .. })
    ));
    assert!(!rep_fb.stages[&StageKey::new("GATE-DLV-00", "m0")].satisfied);
    assert!(matches!(
        rep_fb.stages[&StageKey::new("GATE-DLV-00", "m0")].missing_reason,
        Some(MissingReason::StalePrerequisite { .. })
    ));

    // Catalogue structural errors: cycle & duplicate witness id & registry digest mismatch.
    let cyc_a = GateStageSpec {
        gate_id: "GATE-CYC-A".into(),
        stage: "m0".into(),
        aliases: BTreeSet::new(),
        milestone: "M0".into(),
        acceptance: AcceptanceClass::Pass,
        claim_kind: ClaimKind::D,
        permitted_outcomes: BTreeSet::from([OutcomeKind::Pass]),
        permitted_not_run_reasons: BTreeSet::new(),
        not_run_preserves_prior_pass: false,
        required_subject: SUBJECT_M0.into(),
        required_scope: "m0".into(),
        forbidden_scopes: BTreeSet::new(),
        prerequisites: vec![StageKey::new("GATE-CYC-B", "m0")],
        allow_earlier_commit_equivalence: false,
    };
    let cyc_b = GateStageSpec {
        gate_id: "GATE-CYC-B".into(),
        prerequisites: vec![StageKey::new("GATE-CYC-A", "m0")],
        ..cyc_a.clone()
    };
    let cyc_err = GateCatalogue::new("cyc", reg_digest(), vec![cyc_a, cyc_b]).expect_err("cycle rejected");
    assert_eq!(cyc_err.kind, ErrorKind::InvalidValue);

    let mut bad_cut = base_cut(&[("GATE-CORE-01", "m0")]);
    bad_cut.registry_digest = hash(b"wrong-registry");
    let cut_err = evaluate_gates(&cat, &bad_cut, &[], &[], &[]).expect_err("mismatched registry digest rejected");
    assert_eq!(cut_err.field, "registry_digest");

    let dup_w = mk_witness("gtr_dup", 1, "GATE-CORE-01", "m0", "m0/core", ClaimKind::D, WitnessOutcome::Pass);
    let dup_err = evaluate_gates(&cat, &base_cut(&[("GATE-CORE-01", "m0")]), &[dup_w.clone(), dup_w], &[], &[])
        .expect_err("duplicate record_id rejected");
    assert_eq!(dup_err.kind, ErrorKind::DuplicateIdentity);

    // Duplicate missing stages differing only by whitespace must deduplicate in per_class_counts.
    let mut dup_missing_cut = base_cut(&[]);
    dup_missing_cut.required_stages.insert(StageKey::new("GATE-UNREG", "s1"));
    dup_missing_cut.required_stages.insert(StageKey::new("GATE-UNREG", " s1 "));
    let dup_miss_rep = evaluate_gates(&cat, &dup_missing_cut, &[], &[], &[]).unwrap();
    assert_eq!(dup_miss_rep.stages.len(), 1);
    assert_eq!(dup_miss_rep.per_class_counts["missing"].total, 1);

    // Latest non-superseded owner decision governs: a newer expired decision must NOT be shadowed
    // by an older active decision.
    let older_active = OwnerDecisionEvidence {
        open_id: "OPEN-001".into(),
        odr_id: "odr_older_active".into(),
        approved_scope: "m0/owner-approved".into(),
        decided_at_unix_secs: 1_750_000_000,
        expires_at_unix_secs: None,
        superseded: false,
        decision_digest: hash(b"odr-older-active"),
    };
    let newer_expired = OwnerDecisionEvidence {
        open_id: "OPEN-001".into(),
        odr_id: "odr_newer_expired".into(),
        approved_scope: "m0/owner-approved".into(),
        decided_at_unix_secs: 1_750_000_500,
        expires_at_unix_secs: Some(1_750_000_900),
        superseded: false,
        decision_digest: hash(b"odr-newer-expired"),
    };
    let mut w_cond = mk_witness(
        "gtr_cond_shadow", 5, "GATE-OPEN-COND", "m0", "m0/owner-approved", ClaimKind::D, WitnessOutcome::Pass,
    );
    w_cond.owner_decision_id = Some("odr_older_active".into());
    let rep_shadow = evaluate_gates(
        &cat,
        &base_cut(&[("GATE-OPEN-COND", "m0")]),
        &[w_cond],
        &[],
        &[older_active, newer_expired],
    )
    .unwrap();
    let st_shadow = &rep_shadow.stages[&StageKey::new("GATE-OPEN-COND", "m0")];
    assert!(!st_shadow.satisfied, "newer expired decision must override older un-superseded decision");
    assert_eq!(st_shadow.missing_reason.as_ref().unwrap().code_token(), "stale_closure");

    // Catalogue digest must change when forbidden_scopes changes.
    let mut cat_specs_b = vec![GateStageSpec {
        gate_id: "GATE-DIG".into(),
        stage: "m0".into(),
        aliases: BTreeSet::new(),
        milestone: "M0".into(),
        acceptance: AcceptanceClass::Pass,
        claim_kind: ClaimKind::D,
        permitted_outcomes: BTreeSet::from([OutcomeKind::Pass]),
        permitted_not_run_reasons: BTreeSet::new(),
        not_run_preserves_prior_pass: false,
        required_subject: SUBJECT_M0.into(),
        required_scope: "m0/core".into(),
        forbidden_scopes: BTreeSet::from(["synthetic".into()]),
        prerequisites: Vec::new(),
        allow_earlier_commit_equivalence: false,
    }];
    let cat_a = GateCatalogue::new("v1", reg_digest(), cat_specs_b.clone()).unwrap();
    cat_specs_b[0].forbidden_scopes.insert("draft".into());
    let cat_b = GateCatalogue::new("v1", reg_digest(), cat_specs_b).unwrap();
    assert_ne!(cat_a.digest(), cat_b.digest(), "catalogue digest must commit to forbidden_scopes");
}

#[test]
#[ignore = "invoked by tests/e2e/gate_evaluator_kernel.sh through this Cargo test executable"]
fn bd397_kernel_probe() {
    let case = env::var("FPLINE_BD397_CASE").expect("FPLINE_BD397_CASE");
    let mut out = io::stdout().lock();
    match eval_named_case(case.trim()) {
        Ok((req, status, detail, selected, digest)) => {
            writeln!(out, "\nBD397\tOK\t{req}\t{status}\t{detail}\t{selected}\t{digest}\tEND").unwrap();
            out.flush().unwrap();
        }
        Err(msg) => {
            writeln!(out, "\nBD397\tERR\t{msg}\tEND").unwrap();
            out.flush().unwrap();
            process::exit(2);
        }
    }
}

#[test]
fn e2e_bd_397_gate_evaluator_kernel() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let log = env::temp_dir().join(format!("fpline-bd-397-{}-{stamp}.ndjson", process::id()));
    let result = Command::new("bash")
        .arg(root.join("tests/e2e/gate_evaluator_kernel.sh"))
        .current_dir(&root)
        .env("FPLINE_GATE_EVAL_BIN", env::current_exe().unwrap())
        .env("FPLINE_TESTLOG_OUT", &log)
        .output()
        .expect("run BD-397 gate evaluator kernel e2e script");
    assert!(
        result.status.success(),
        "BD-397 e2e failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
}
