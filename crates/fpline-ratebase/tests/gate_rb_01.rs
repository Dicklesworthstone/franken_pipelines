//! Comprehensive unit, metamorphic, negative, and golden-byte tests for `BD-236`
//! (`fpline_ratebase::gate_rb01` `GATE-RB-01` composite verdict evaluator).

use std::collections::BTreeSet;

use fpline_core::{Digest, hash::hash};
use fpline_ratebase::gate_rb01::{
    B5_T0_SPINE_DIAGNOSIS, ChildEvidenceDetail, ChildOutcome, ChildWitness, CompositeDisposition,
    GATE_RB_01_ID, GateRb01Cut, GateRb01Error, GateRb01Stage, IneligibilityReason,
    compute_ka_rb_01_fix_cycle, evaluate_gate_rb01,
};
use fpline_units::Rational;

fn d(label: &str) -> Digest {
    hash(label.as_bytes())
}

fn base_cut() -> GateRb01Cut {
    let mut admitted = BTreeSet::new();
    for slot in GateRb01Stage::ALL {
        admitted.insert(d(&format!("m0-input:{}", slot.stage_key())));
    }
    GateRb01Cut {
        commit: "abc1234567890".into(),
        build_profile: "m0".into(),
        anchor_id: "anc_0000000000000001".into(),
        anchor_digest: d("anchor:1"),
        registry_digest: d("registry:gates:v1"),
        filing_cohort_digest: d("cohort:m0:2026"),
        subject: "M0".into(),
        scope: "m0".into(),
        enforce_m0_ingested_inputs: true,
        admitted_m0_inputs: admitted,
    }
}

fn witness_for(cut: &GateRb01Cut, slot: GateRb01Stage, seq: u64, outcome: ChildOutcome) -> ChildWitness {
    let (gate_id, stage) = slot.child_gate_and_stage();
    let detail = match slot {
        GateRb01Stage::KaRb01Nopr | GateRb01Stage::KaRb01Final => ChildEvidenceDetail::KaRb01 {
            abs_delta_pp: Rational::new(0, 1).unwrap(),
        },
        GateRb01Stage::GateRb04 => ChildEvidenceDetail::GateRb04 {
            deterministic_caught: [1; 8],
            stochastic_caught: [200; 4],
            direct_control_all_caught: true,
        },
        GateRb01Stage::KaRbGasReplay => ChildEvidenceDetail::KaRbGas {
            matched_cases: 10,
            total_cases: 12,
            unresolved_ngpl_years: 2,
        },
        _ => ChildEvidenceDetail::Standard,
    };
    ChildWitness {
        record_id: format!("gtr_{seq:04}_{}", slot.stage_key().replace('/', "_")),
        record_digest: d(&format!("rec:{seq}:{}", slot.stage_key())),
        seq,
        gate_id: gate_id.into(),
        stage: stage.into(),
        offered_slot: None,
        subject: cut.subject.clone(),
        scope: cut.scope.clone(),
        commit: cut.commit.clone(),
        build_profile: cut.build_profile.clone(),
        anchor_id: cut.anchor_id.clone(),
        anchor_digest: cut.anchor_digest,
        registry_digest: cut.registry_digest,
        filing_cohort_digest: cut.filing_cohort_digest,
        outcome,
        measured_denominators: 1,
        log_valid: true,
        threshold_row_digest: d(&format!("thresh:{}", slot.stage_key())),
        input_digests: vec![if slot == GateRb01Stage::SpineReplay {
            d(&format!("m0-input:{}", GateRb01Stage::SpineProvenance.stage_key()))
        } else {
            d(&format!("m0-input:{}", slot.stage_key()))
        }],
        cited_prerequisites: Vec::new(),
        earlier_commit_equivalence_digest: None,
        detail,
    }
}

fn complete_blocking_witnesses(cut: &GateRb01Cut) -> Vec<ChildWitness> {
    GateRb01Stage::BLOCKING
        .iter()
        .enumerate()
        .map(|(i, &slot)| witness_for(cut, slot, (i + 1) as u64, ChildOutcome::Pass))
        .collect()
}

#[test]
fn incomplete_cut_records_each_eligible_failure_and_only_that_failure() {
    let cut = base_cut();
    let empty = evaluate_gate_rb01(&cut, &[], 0).unwrap();
    assert_eq!(empty.disposition, CompositeDisposition::NotRunIncomplete);
    assert_eq!(empty.missing_blocking.len(), 9);
    assert!(!empty.acceptance_permitted && empty.stop_request.is_none());
    for slot in GateRb01Stage::BLOCKING {
        let mut child = witness_for(&cut, slot, 1, ChildOutcome::Fail);
        let verdict = evaluate_gate_rb01(&cut, std::slice::from_ref(&child), 0).unwrap();
        assert_eq!(verdict.disposition, CompositeDisposition::Fail);
        assert_eq!(verdict.missing_blocking.len(), 8);
        assert!(!verdict.acceptance_permitted);
        assert_eq!(verdict.stop_request.unwrap().failing_stages, [slot.stage_key()]);
        child.input_digests.clear();
        let bad = evaluate_gate_rb01(&cut, &[child], 0).unwrap();
        assert_eq!(bad.disposition, CompositeDisposition::NotRunIncomplete);
        assert_eq!(bad.blocking_stages[&slot].missing_reason, Some(IneligibilityReason::InputNotM0Ingested));
        assert!(bad.stop_request.is_none());
    }
}

#[test]
fn prerequisites_must_be_earlier_eligible_receipts_on_this_cut() {
    let cut = base_cut();
    let mut ws = complete_blocking_witnesses(&cut);
    ws[1].cited_prerequisites = vec![ws[0].record_id.clone()];
    ws[2].cited_prerequisites = vec![ws[1].record_id.clone()];
    let evaluate = |ws: &[ChildWitness]| evaluate_gate_rb01(&cut, ws, 0).unwrap();
    assert_eq!(evaluate(&ws).disposition, CompositeDisposition::Pass);
    for wrong in ["gtr_missing", &ws[2].record_id, &ws[8].record_id] {
        let mut bad = ws.clone();
        bad[1].cited_prerequisites = vec![wrong.to_owned()];
        let verdict = evaluate(&bad);
        for slot in [GateRb01Stage::SpineReplay, GateRb01Stage::KaRb01Nopr] {
            assert_eq!(verdict.blocking_stages[&slot].missing_reason, Some(IneligibilityReason::IneligiblePrerequisite));
        }
    }
    let mut stale = ws.clone();
    stale[0].anchor_digest = d("other-cut");
    assert_eq!(evaluate(&stale).missing_blocking.len(), 3);
    ws.push(witness_for(&cut, GateRb01Stage::SpineProvenance, 10, ChildOutcome::Fail));
    assert_eq!(evaluate(&ws).disposition, CompositeDisposition::Fail);
    ws.push(witness_for(&cut, GateRb01Stage::SpineProvenance, 11, ChildOutcome::Pass));
    assert_eq!(evaluate(&ws).missing_blocking.len(), 2, "repair requires fresh dependents");
}

#[test]
fn spine_requires_the_same_ordered_inventory_even_if_each_raw_object_was_admitted() {
    let cut = base_cut();
    let mut ws = complete_blocking_witnesses(&cut);
    let [a, b] = [ws[0].input_digests[0], ws[2].input_digests[0]];
    ws[0].input_digests = vec![a, b];
    ws[1].input_digests = vec![a, b];
    let pass = evaluate_gate_rb01(&cut, &ws, 0).unwrap();
    assert_eq!(pass.disposition, CompositeDisposition::Pass);
    for inventory in [vec![b, a], vec![b], vec![a, a], vec![a, ws[3].input_digests[0]]] {
        let mut replay = witness_for(&cut, GateRb01Stage::SpineReplay, 20, ChildOutcome::Pass);
        replay.input_digests = inventory;
        let mut replaced = ws.clone();
        replaced.push(replay);
        let v = evaluate_gate_rb01(&cut, &replaced, 0).unwrap();
        let row = &v.blocking_stages[&GateRb01Stage::SpineReplay];
        assert_eq!(v.disposition, CompositeDisposition::NotRunIncomplete);
        assert_eq!(row.missing_reason, Some(IneligibilityReason::SpineInventoryMismatch));
        assert!(row.selected_record_digest.is_none() && v.stop_request.is_none());
        assert_ne!(v.verdict_digest, pass.verdict_digest);
        replaced[8].outcome = ChildOutcome::Fail;
        assert_eq!(evaluate_gate_rb01(&cut, &replaced, 0).unwrap().disposition, CompositeDisposition::Fail);
    }
}

#[test]
fn one_receipt_cannot_fill_two_slots() {
    let cut = base_cut();
    for same_id in [true, false] {
        let mut ws = complete_blocking_witnesses(&cut);
        if same_id {
            ws[5].record_id = ws[4].record_id.clone();
        } else {
            ws[5].record_digest = ws[4].record_digest;
        }
        let v = evaluate_gate_rb01(&cut, &ws, 0).unwrap();
        assert_eq!(v.disposition, CompositeDisposition::NotRunIncomplete);
        assert_eq!(v.missing_blocking.len(), 2);
    }
    assert!(GateRb01Stage::match_child("KA-RB-03", "KA-RB-03").is_none());
    assert!(GateRb01Stage::match_child("GATE-STORE-01", "GATE-RB-01/spine.replay").is_none());
    assert!(GateRb01Stage::match_child("GATE-DATA-02", "GATE-RB-01/spine.provenance").is_none());
    assert!(GateRb01Stage::match_child("GATE-STORE-01", " k ").is_none());
    assert_eq!(GateRb01Stage::match_child("KA-RB-02", "KA-RB-02/M0/movement"),
        Some(GateRb01Stage::KaRb02Movement));
}

#[test]
fn all_children_pass_reported_present() {
    let cut = base_cut();
    let mut ws = complete_blocking_witnesses(&cut);
    ws.push(witness_for(&cut, GateRb01Stage::KaRb01R, 10, ChildOutcome::Pass));
    ws.push(witness_for(&cut, GateRb01Stage::KaRbGasReplay, 11, ChildOutcome::Pass));

    let v = evaluate_gate_rb01(&cut, &ws, 0).expect("evaluate complete cut");
    assert_eq!(v.gate_id, GATE_RB_01_ID);
    assert_eq!(v.disposition, CompositeDisposition::Pass);
    assert!(v.acceptance_permitted);
    assert!(v.stop_request.is_none());
    assert_eq!(v.blocking_stages.len(), 9);
    assert_eq!(v.report_stages.len(), 2);
    assert!(v.bd_107_report_attendance_met);
    assert!(v.staff_comparable_gas_claim_allowed);
    assert!(v.independent_lineage_claim_allowed);
    assert_ne!(v.verdict_digest, Digest::from_bytes([0u8; 32]));
}

#[test]
fn one_workpaper_missing_yields_not_run_incomplete_without_stop_request() {
    let cut = base_cut();
    let ws: Vec<ChildWitness> = complete_blocking_witnesses(&cut)
        .into_iter()
        .filter(|w| !(w.gate_id == "KA-RB-01" && w.stage == "final"))
        .collect();

    let v = evaluate_gate_rb01(&cut, &ws, 0).expect("evaluate incomplete cut");
    assert_eq!(v.disposition, CompositeDisposition::NotRunIncomplete);
    assert!(!v.acceptance_permitted);
    assert!(v.stop_request.is_none());
    assert_eq!(
        v.missing_blocking,
        vec![("KA-RB-01/final", "BD-076", IneligibilityReason::MissingEvidence)]
    );
}

#[test]
fn ceiling_witness_substitutions_refused_as_ineligible() {
    let cut = base_cut();
    let without_movement: Vec<ChildWitness> = complete_blocking_witnesses(&cut)
        .into_iter()
        .filter(|w| !(w.gate_id == "KA-RB-02" && w.stage == "M0/movement"))
        .collect();

    // 1. Omit movement -> NOT-RUN incomplete.
    let v1 = evaluate_gate_rb01(&cut, &without_movement, 0).unwrap();
    assert_eq!(v1.disposition, CompositeDisposition::NotRunIncomplete);
    assert_eq!(
        v1.blocking_stages[&GateRb01Stage::KaRb02Movement].missing_reason,
        Some(IneligibilityReason::MissingEvidence)
    );

    // 2. Offer M0/multiplier as M0/movement -> StageMismatch -> still NOT-RUN incomplete.
    let mut ws2 = without_movement.clone();
    let mut mult_sub = witness_for(&cut, GateRb01Stage::KaRb02Multiplier, 20, ChildOutcome::Pass);
    mult_sub.offered_slot = Some(GateRb01Stage::KaRb02Movement);
    ws2.push(mult_sub);
    let v2 = evaluate_gate_rb01(&cut, &ws2, 0).unwrap();
    assert_eq!(v2.disposition, CompositeDisposition::NotRunIncomplete);
    assert_eq!(
        v2.blocking_stages[&GateRb01Stage::KaRb02Movement].missing_reason,
        Some(IneligibilityReason::StageMismatch)
    );

    // 3. Offer movement from another cut -> CutMismatch -> NOT-RUN incomplete.
    let mut ws3 = without_movement.clone();
    let mut other_cut = witness_for(&cut, GateRb01Stage::KaRb02Movement, 21, ChildOutcome::Pass);
    other_cut.anchor_id = "anc_9999999999999999".into();
    ws3.push(other_cut);
    let v3 = evaluate_gate_rb01(&cut, &ws3, 0).unwrap();
    assert_eq!(v3.disposition, CompositeDisposition::NotRunIncomplete);
    assert_eq!(
        v3.blocking_stages[&GateRb01Stage::KaRb02Movement].missing_reason,
        Some(IneligibilityReason::CutMismatch)
    );

    // 4. Offer M2 ceiling-audit record as M0/movement -> StageMismatch -> NOT-RUN incomplete.
    let mut ws4 = without_movement;
    let mut m2_sub = witness_for(&cut, GateRb01Stage::KaRb02Movement, 22, ChildOutcome::Pass);
    m2_sub.stage = "M2/ceiling-audit".into();
    m2_sub.offered_slot = Some(GateRb01Stage::KaRb02Movement);
    ws4.push(m2_sub);
    let v4 = evaluate_gate_rb01(&cut, &ws4, 0).unwrap();
    assert_eq!(v4.disposition, CompositeDisposition::NotRunIncomplete);
    assert_eq!(
        v4.blocking_stages[&GateRb01Stage::KaRb02Movement].missing_reason,
        Some(IneligibilityReason::StageMismatch)
    );
}

#[test]
fn ka_rb_01_delta_above_1e_9_fails_without_consulting_superseded_b5_tolerance() {
    let cut = base_cut();
    let mut ws = complete_blocking_witnesses(&cut);
    for w in &mut ws {
        if w.gate_id == "KA-RB-01" && w.stage == "nopr" {
            // 2e-9 pp exceeds 1e-9 pp (even though far below superseded B5 0.05 pp!).
            w.detail = ChildEvidenceDetail::KaRb01 {
                abs_delta_pp: Rational::new(2, 1_000_000_000).unwrap(),
            };
        }
    }
    let v = evaluate_gate_rb01(&cut, &ws, 0).unwrap();
    assert_eq!(v.disposition, CompositeDisposition::Fail);
    assert!(!v.acceptance_permitted);
    let sr = v.stop_request.as_ref().expect("stop_request on eligible FAIL");
    assert_eq!(sr.failing_stages, vec!["KA-RB-01/nopr"]);
    assert_eq!(sr.ka_rb_01_fix_cycle, 1);
    assert!(sr.b5_t0_spine_diagnosis.is_none());

    // Second consecutive adverse KA-RB-01 cut triggers B5 T-0 diagnosis!
    let v2 = evaluate_gate_rb01(&cut, &ws, 1).unwrap();
    let sr2 = v2.stop_request.as_ref().expect("stop_request");
    assert_eq!(sr2.ka_rb_01_fix_cycle, 2);
    assert_eq!(sr2.b5_t0_spine_diagnosis, Some(B5_T0_SPINE_DIAGNOSIS));
}

#[test]
fn ka_rb_01r_failed_and_ka_rb_gas_missing_or_failed_keep_blocking_pass_intact() {
    let cut = base_cut();
    let mut ws = complete_blocking_witnesses(&cut);
    // Supply KA-RB-01R FAIL (historical proxy 192/154) and omit KA-RB-GAS.
    ws.push(witness_for(&cut, GateRb01Stage::KaRb01R, 10, ChildOutcome::Fail));

    let v1 = evaluate_gate_rb01(&cut, &ws, 0).unwrap();
    assert_eq!(v1.disposition, CompositeDisposition::Pass);
    assert!(v1.acceptance_permitted);
    assert!(!v1.bd_107_report_attendance_met, "missing KA-RB-GAS must keep BD-107 attendance open");
    assert!(!v1.independent_lineage_claim_allowed);
    assert!(!v1.staff_comparable_gas_claim_allowed);
    assert_eq!(v1.report_stages[&GateRb01Stage::KaRb01R].outcome, Some(ChildOutcome::Fail));
    assert!(v1.report_stages[&GateRb01Stage::KaRb01R].attendance_met);

    // Now supply measured adverse KA-RB-GAS report: attendance met, staff claim still withheld!
    ws.push(witness_for(&cut, GateRb01Stage::KaRbGasReplay, 11, ChildOutcome::Fail));
    let v2 = evaluate_gate_rb01(&cut, &ws, 0).unwrap();
    assert_eq!(v2.disposition, CompositeDisposition::Pass);
    assert!(v2.bd_107_report_attendance_met);
    assert!(!v2.staff_comparable_gas_claim_allowed);
}

#[test]
fn each_mutation_class_distinguishes_a_measured_miss_from_an_impossible_count() {
    let cut = base_cut();
    let slot = GateRb01Stage::GateRb04;
    for class in 0..12 {
        let mut observations = complete_blocking_witnesses(&cut);
        let index = observations.iter().position(|w| w.gate_id == "GATE-RB-04").unwrap();
        let mut missed = observations[index].clone();
        let mut malformed = missed.clone();
        malformed.seq += 100;
        malformed.record_id.push_str("_overcount");
        malformed.record_digest = d(&malformed.record_id);
        for (w, excess) in [(&mut missed, false), (&mut malformed, true)] {
            let ChildEvidenceDetail::GateRb04 { deterministic_caught, stochastic_caught, .. }
                = &mut w.detail else { unreachable!() };
            if class < 8 {
                deterministic_caught[class] = if excess { 2 } else { 0 };
            } else {
                stochastic_caught[class - 8] = if excess { 201 } else { 199 };
            }
        }
        observations[index] = malformed.clone();
        let absent = evaluate_gate_rb01(&cut, &observations, 0).unwrap();
        assert_eq!(absent.disposition, CompositeDisposition::NotRunIncomplete);
        assert_eq!(absent.blocking_stages[&slot].missing_reason, Some(IneligibilityReason::InvalidWitnessMetadata));
        assert!(absent.stop_request.is_none());

        // A newer malformed observation must not erase an earlier genuine miss.
        observations.push(missed.clone());
        let fail = evaluate_gate_rb01(&cut, &observations, 0).unwrap();
        assert_eq!(fail.disposition, CompositeDisposition::Fail);
        assert_eq!(fail.stop_request.unwrap().failing_stages, [slot.stage_key()]);
        assert_eq!(fail.blocking_stages[&slot].selected_record_id, Some(missed.record_id));
        assert_eq!(fail.blocking_stages[&slot].rejected_candidates,
            [(malformed.record_id, IneligibilityReason::InvalidWitnessMetadata)]);
    }
}

#[test]
fn gate_rb04_macro_80_and_11_of_12_and_direct_control_missed_all_fail() {
    let cut = base_cut();

    // Case 1: exact 80% macro-average (7 det at 1/1, 1 det at 0/1; stoch 200, 200, 120, 0) -> FAIL.
    let mut ws1 = complete_blocking_witnesses(&cut);
    ws1.iter_mut()
        .find(|w| w.gate_id == "GATE-RB-04")
        .unwrap()
        .detail = ChildEvidenceDetail::GateRb04 {
        deterministic_caught: [1, 1, 1, 1, 1, 1, 1, 0],
        stochastic_caught: [200, 200, 120, 0],
        direct_control_all_caught: true,
    };
    let v1 = evaluate_gate_rb01(&cut, &ws1, 0).unwrap();
    assert_eq!(v1.disposition, CompositeDisposition::Fail);
    assert!(v1.stop_request.is_some());

    // Case 2: 11/12 classes perfect, 1 deterministic class missed -> FAIL.
    let mut ws2 = complete_blocking_witnesses(&cut);
    ws2.iter_mut()
        .find(|w| w.gate_id == "GATE-RB-04")
        .unwrap()
        .detail = ChildEvidenceDetail::GateRb04 {
        deterministic_caught: [1, 1, 1, 1, 1, 1, 1, 0],
        stochastic_caught: [200, 200, 200, 200],
        direct_control_all_caught: true,
    };
    let v2 = evaluate_gate_rb01(&cut, &ws2, 0).unwrap();
    assert_eq!(v2.disposition, CompositeDisposition::Fail);

    // Case 3: all 12 classes caught downstream, direct control missed -> FAIL.
    let mut ws3 = complete_blocking_witnesses(&cut);
    ws3.iter_mut()
        .find(|w| w.gate_id == "GATE-RB-04")
        .unwrap()
        .detail = ChildEvidenceDetail::GateRb04 {
        deterministic_caught: [1; 8],
        stochastic_caught: [200; 4],
        direct_control_all_caught: false,
    };
    let v3 = evaluate_gate_rb01(&cut, &ws3, 0).unwrap();
    assert_eq!(v3.disposition, CompositeDisposition::Fail);
    assert_eq!(
        v3.blocking_stages[&GateRb01Stage::GateRb04].domain_failure_reason.as_deref(),
        Some("gate_rb_04_direct_control_missed")
    );
}

#[test]
fn input_not_m0_ingested_and_spine_stage_f_and_cohort_mismatch_and_equivalence() {
    let cut = base_cut();

    // 1. Hand-loaded input digest not in admitted_m0_inputs -> InputNotM0Ingested.
    let mut ws_hand = complete_blocking_witnesses(&cut);
    ws_hand
        .iter_mut()
        .find(|w| w.gate_id == "KA-RB-03")
        .unwrap()
        .input_digests = vec![d("hand-loaded-excel-bypass")];
    let v_hand = evaluate_gate_rb01(&cut, &ws_hand, 0).unwrap();
    assert_eq!(v_hand.disposition, CompositeDisposition::NotRunIncomplete);
    assert_eq!(
        v_hand.blocking_stages[&GateRb01Stage::KaRb03].missing_reason,
        Some(IneligibilityReason::InputNotM0Ingested)
    );

    // 2. Stage f substituted for GATE-STORE-01 stage k -> StageMismatch.
    let mut ws_stage_f: Vec<ChildWitness> = complete_blocking_witnesses(&cut)
        .into_iter()
        .filter(|w| w.gate_id != "GATE-STORE-01")
        .collect();
    let mut sf = witness_for(&cut, GateRb01Stage::SpineReplay, 30, ChildOutcome::Pass);
    sf.stage = "f".into();
    sf.offered_slot = Some(GateRb01Stage::SpineReplay);
    ws_stage_f.push(sf);
    let v_sf = evaluate_gate_rb01(&cut, &ws_stage_f, 0).unwrap();
    assert_eq!(v_sf.disposition, CompositeDisposition::NotRunIncomplete);
    assert_eq!(
        v_sf.blocking_stages[&GateRb01Stage::SpineReplay].missing_reason,
        Some(IneligibilityReason::StageMismatch)
    );

    // 3. Mismatched filing_cohort_digest -> CohortMismatch.
    let mut ws_coh = complete_blocking_witnesses(&cut);
    ws_coh
        .iter_mut()
        .find(|w| w.gate_id == "GATE-DATA-02")
        .unwrap()
        .filing_cohort_digest = d("stale-cohort-2024");
    let v_coh = evaluate_gate_rb01(&cut, &ws_coh, 0).unwrap();
    assert_eq!(v_coh.disposition, CompositeDisposition::NotRunIncomplete);
    assert_eq!(
        v_coh.blocking_stages[&GateRb01Stage::SpineProvenance].missing_reason,
        Some(IneligibilityReason::CohortMismatch)
    );

    // 4. Earlier commit without equivalence -> ineligible; with recorded equivalence -> PASS.
    let mut ws_eq = complete_blocking_witnesses(&cut);
    let ka04 = ws_eq.iter_mut().find(|w| w.gate_id == "KA-RB-04").unwrap();
    ka04.commit = "older_commit_sha".into();
    let v_no_eq = evaluate_gate_rb01(&cut, &ws_eq, 0).unwrap();
    assert_eq!(
        v_no_eq.blocking_stages[&GateRb01Stage::KaRb04].missing_reason,
        Some(IneligibilityReason::CommitMismatchWithoutEquivalence)
    );
    ws_eq.iter_mut().find(|w| w.gate_id == "KA-RB-04").unwrap().earlier_commit_equivalence_digest =
        Some(d("equiv-proof:ka-rb-04"));
    let v_with_eq = evaluate_gate_rb01(&cut, &ws_eq, 0).unwrap();
    assert_eq!(v_with_eq.disposition, CompositeDisposition::Pass);
}

#[test]
fn proof_cycle_and_foreign_child_and_fix_cycle_counter() {
    let cut = base_cut();

    // 1. Citing GATE-RB-05 or GATE-DLV-00 as input or prerequisite fails with ProofCycle.
    let mut ws_cyc = complete_blocking_witnesses(&cut);
    ws_cyc[0].cited_prerequisites.push("GATE-RB-05".into());
    assert!(matches!(
        evaluate_gate_rb01(&cut, &ws_cyc, 0),
        Err(GateRb01Error::ProofCycle { cited, .. }) if cited == "GATE-RB-05"
    ));

    // A cycle remains a hard error for that cut. It cannot mask a
    // subsequent cut's first eligible failure.
    ws_cyc[0].anchor_id = "anc_older".into();
    ws_cyc[8].outcome = ChildOutcome::Fail;
    let adverse = evaluate_gate_rb01(&cut, &ws_cyc, 0).unwrap();
    assert_eq!(adverse.stop_request.unwrap().failing_stages, ["GATE-RB-04"]);

    let mut ws_dlv = complete_blocking_witnesses(&cut);
    let mut dlv = witness_for(&cut, GateRb01Stage::KaRb03, 99, ChildOutcome::Pass);
    dlv.gate_id = "GATE-DLV-00".into();
    ws_dlv.push(dlv);
    assert!(matches!(
        evaluate_gate_rb01(&cut, &ws_dlv, 0),
        Err(GateRb01Error::ProofCycle { cited, .. }) if cited == "GATE-DLV-00"
    ));

    // 2. Shadow-executor / FA child offered for a blocking slot is rejected as ForeignOrDisallowedChild.
    let mut ws_fa: Vec<ChildWitness> = complete_blocking_witnesses(&cut)
        .into_iter()
        .filter(|w| w.gate_id != "KA-RB-04")
        .collect();
    let mut fa = witness_for(&cut, GateRb01Stage::KaRb04, 40, ChildOutcome::Pass);
    fa.gate_id = "KA-FA-01".into();
    fa.offered_slot = Some(GateRb01Stage::KaRb04);
    ws_fa.push(fa);
    let v_fa = evaluate_gate_rb01(&cut, &ws_fa, 0).unwrap();
    assert_eq!(v_fa.disposition, CompositeDisposition::NotRunIncomplete);
    assert_eq!(
        v_fa.blocking_stages[&GateRb01Stage::KaRb04].missing_reason,
        Some(IneligibilityReason::ForeignOrDisallowedChild)
    );

    // 3. Fix-cycle counter: 1 on first adverse, 2 on consecutive adverse, reset to 0 on PASS.
    assert_eq!(compute_ka_rb_01_fix_cycle(&[ChildOutcome::Fail]), 1);
    assert_eq!(compute_ka_rb_01_fix_cycle(&[ChildOutcome::Fail, ChildOutcome::Fail]), 2);
    assert_eq!(
        compute_ka_rb_01_fix_cycle(&[ChildOutcome::Fail, ChildOutcome::Fail, ChildOutcome::Pass]),
        0
    );
    assert_eq!(
        compute_ka_rb_01_fix_cycle(&[
            ChildOutcome::Fail,
            ChildOutcome::Pass,
            ChildOutcome::Fail,
        ]),
        1
    );
}

#[test]
fn permutation_invariance_supersession_unrelated_subject_and_monotonicity() {
    let cut = base_cut();
    let ws = complete_blocking_witnesses(&cut);
    let v_fwd = evaluate_gate_rb01(&cut, &ws, 0).unwrap();

    // 1. Reversed input order produces bit-identical canonical bytes & digest.
    let mut ws_rev = ws.clone();
    ws_rev.reverse();
    let v_rev = evaluate_gate_rb01(&cut, &ws_rev, 0).unwrap();
    assert_eq!(v_fwd.canonical_bytes(), v_rev.canonical_bytes());
    assert_eq!(v_fwd.verdict_digest, v_rev.verdict_digest);

    // 2. Adding an unrelated subject's FAIL leaves verdict unchanged.
    let mut ws_other = ws.clone();
    let mut other = witness_for(&cut, GateRb01Stage::KaRb03, 50, ChildOutcome::Fail);
    other.subject = "M2".into();
    ws_other.push(other);
    let v_other = evaluate_gate_rb01(&cut, &ws_other, 0).unwrap();
    assert_eq!(v_other.disposition, CompositeDisposition::Pass);
    assert_eq!(v_other.verdict_digest, v_fwd.verdict_digest);

    // 3. Newer same-subject FAIL flips earlier PASS to FAIL; narrower/sibling scope PASS cannot rescue it!
    let mut ws_sup = ws.clone();
    ws_sup.push(witness_for(&cut, GateRb01Stage::KaRb03, 60, ChildOutcome::Fail));
    let mut narrow_rescue = witness_for(&cut, GateRb01Stage::KaRb03, 61, ChildOutcome::Pass);
    narrow_rescue.scope = "m0/partial".into();
    ws_sup.push(narrow_rescue);
    let v_sup = evaluate_gate_rb01(&cut, &ws_sup, 0).unwrap();
    assert_eq!(v_sup.disposition, CompositeDisposition::Fail);

    // 4. Monotonicity: turning any blocking child from PASS to FAIL never turns FAIL into PASS.
    for slot in GateRb01Stage::BLOCKING {
        let mut ws_m = ws.clone();
        let (gid, stg) = slot.child_gate_and_stage();
        ws_m.iter_mut()
            .find(|w| w.gate_id == gid && w.stage == stg)
            .unwrap()
            .outcome = ChildOutcome::Fail;
        let vm = evaluate_gate_rb01(&cut, &ws_m, 0).unwrap();
        assert_eq!(
            vm.disposition,
            CompositeDisposition::Fail,
            "flipping blocking stage {} to FAIL must yield composite FAIL",
            slot.stage_key()
        );
    }

    // 5. Changing threshold_row_digest changes verdict_digest (verdict binds every child threshold row).
    let mut ws_thr = ws.clone();
    ws_thr[0].threshold_row_digest = d("changed-threshold-row-v2");
    let v_thr = evaluate_gate_rb01(&cut, &ws_thr, 0).unwrap();
    assert_eq!(v_thr.disposition, CompositeDisposition::Pass);
    assert_ne!(v_thr.verdict_digest, v_fwd.verdict_digest);
}

#[test]
fn each_blank_cut_field_and_zero_cut_digest_is_refused_before_any_witness_is_read() {
    type Edit = fn(&mut GateRb01Cut);
    assert!(evaluate_gate_rb01(&base_cut(), &[], 0).is_ok(), "the base cut is valid even with no witnesses");
    let digests = "anchor_digest, registry_digest, and filing_cohort_digest must be non-zero";
    let cases: [(Edit, &str); 9] = [
        (|c| c.commit = String::new(), "commit must not be empty"),
        (|c| c.build_profile = " ".into(), "build_profile must not be empty"),
        (|c| c.anchor_id = "\t".into(), "anchor_id must not be empty"),
        (|c| c.subject = String::new(), "subject and scope must not be empty"),
        (|c| c.scope = "  ".into(), "subject and scope must not be empty"),
        (|c| c.anchor_digest = Digest::from_bytes([0; 32]), digests),
        (|c| c.registry_digest = Digest::from_bytes([0; 32]), digests),
        (|c| c.filing_cohort_digest = Digest::from_bytes([0; 32]), digests),
        // The first failing field is reported: a blank commit is named before a zero digest.
        (|c| { c.commit = String::new(); c.anchor_digest = Digest::from_bytes([0; 32]); }, "commit must not be empty"),
    ];
    for (edit, reason) in cases {
        let mut cut = base_cut();
        edit(&mut cut);
        // Witnesses minted for the valid cut must not mask the refusal.
        let witnesses: Vec<_> = GateRb01Stage::BLOCKING.iter().enumerate()
            .map(|(i, &slot)| witness_for(&base_cut(), slot, i as u64 + 1, ChildOutcome::Pass)).collect();
        assert_eq!(evaluate_gate_rb01(&cut, &witnesses, 0).unwrap_err(), GateRb01Error::InvalidCut(reason), "{reason}");
    }
}
