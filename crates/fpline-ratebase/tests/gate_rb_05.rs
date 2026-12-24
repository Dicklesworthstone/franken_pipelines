//! Comprehensive unit, R5 C-20 Fixture A/B, product-closure firewall, public-rendition,
//! and metamorphic invariant tests for `BD-240` (`fpline_ratebase::gate_rb05` `GATE-RB-05`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use fpline_core::{Digest, hash::hash};
use fpline_ratebase::gate_rb01::{
    ChildEvidenceDetail, ChildOutcome, ChildWitness, CompositeDisposition, GateRb01Cut,
    GateRb01Stage,
};
use fpline_ratebase::gate_rb05::{
    CapabilityDisposition, ClosureCheckResult, ClosureNode, PublicRenditionError,
    PublicRenditionRequest, RatebaseCapability, ReleaseCommonStage, ReleaseOutcome,
    ReleaseWitness, WithholdReason, attends, check_product_closure, evaluate_gate_rb05,
    publishable, render_public_summary,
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
        commit: "rel2026m0sha".into(),
        build_profile: "m0".into(),
        anchor_id: "anc_0000000000000007".into(),
        anchor_digest: d("anchor:7"),
        registry_digest: d("registry:gates:v1"),
        filing_cohort_digest: d("cohort:m0:2026"),
        subject: "M0".into(),
        scope: "m0".into(),
        enforce_m0_ingested_inputs: true,
        admitted_m0_inputs: admitted,
    }
}

fn rb01_witness(cut: &GateRb01Cut, slot: GateRb01Stage, seq: u64, outcome: ChildOutcome) -> ReleaseWitness {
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
    ReleaseWitness {
        witness: ChildWitness {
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
        },
        catalogue_plan_digest: None,
    }
}

fn extra_witness(
    cut: &GateRb01Cut,
    slot: ReleaseCommonStage,
    seq: u64,
    outcome: ChildOutcome,
    plan_digest: Option<Digest>,
) -> ReleaseWitness {
    let (gate_id, stage) = slot.gate_and_stage();
    ReleaseWitness {
        witness: ChildWitness {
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
            input_digests: Vec::new(),
            cited_prerequisites: Vec::new(),
            earlier_commit_equivalence_digest: None,
            detail: ChildEvidenceDetail::Standard,
        },
        catalogue_plan_digest: plan_digest,
    }
}

fn clean_closure() -> ClosureCheckResult {
    static CHECKED: std::sync::OnceLock<ClosureCheckResult> = std::sync::OnceLock::new();
    CHECKED.get_or_init(|| check_product_closure("BD-240", &product_graph())).clone()
}

fn full_qualified_m0_witnesses(cut: &GateRb01Cut) -> Vec<ReleaseWitness> {
    let mut out: Vec<ReleaseWitness> = GateRb01Stage::BLOCKING
        .iter()
        .enumerate()
        .map(|(i, &slot)| rb01_witness(cut, slot, (i + 1) as u64, ChildOutcome::Pass))
        .collect();
    // KA-RB-01R expected FAIL at M0 (192/154 proxy), KA-RB-GAS measured replay PASS (rebuild is M1).
    out.push(rb01_witness(cut, GateRb01Stage::KaRb01R, 10, ChildOutcome::Fail));
    out.push(rb01_witness(cut, GateRb01Stage::KaRbGasReplay, 11, ChildOutcome::Pass));
    let plan = Some(d("data01-plan:v1"));
    out.push(extra_witness(cut, ReleaseCommonStage::GateData01Catalogue, 12, ChildOutcome::Pass, plan));
    out.push(extra_witness(cut, ReleaseCommonStage::GateData01Linkcheck, 13, ChildOutcome::Pass, plan));
    out.push(extra_witness(cut, ReleaseCommonStage::GateSec01, 14, ChildOutcome::Pass, None));
    out.push(extra_witness(cut, ReleaseCommonStage::GateWord01, 15, ChildOutcome::Pass, None));
    out.push(extra_witness(cut, ReleaseCommonStage::GateQst01, 16, ChildOutcome::Pass, None));
    out
}

fn core_claimed() -> BTreeSet<RatebaseCapability> {
    RatebaseCapability::M0_CORE_CLAIMABLE.into_iter().collect()
}

#[test]
fn every_blocking_vector_and_report_mask_keeps_stop_attendance_and_publication_distinct() {
    use fpline_ratebase::gate_rb01::evaluate_gate_rb01;
    use GateRb01Stage::*;
    // Independent order and denominators from BD-961. Each trit is pass,
    // measured failure, or absent. A report can attend without passing.
    let slots = [SpineProvenance, SpineReplay, KaRb01Nopr, KaRb01Final, KaRb02Multiplier,
        KaRb02Movement, KaRb03, KaRb04, GateRb04];
    let cut = base_cut();
    let base = full_qualified_m0_witnesses(&cut);
    let claims = BTreeSet::from([
        RatebaseCapability::OilIndexReviewReplay, RatebaseCapability::OilCeilingAndScreen,
        RatebaseCapability::OilKeystoneVolume, RatebaseCapability::GasP520Census,
        RatebaseCapability::ReaderQuestions,
    ]);
    assert_eq!(claims, core_claimed());
    let mut without_questions = claims.clone();
    without_questions.remove(&RatebaseCapability::ReaderQuestions);
    let empty = BTreeSet::new();
    let mut totals = [0_u32; 3];
    let mut attended_passes = 0;
    for vector in 0..19_683_u32 {
        let mut trits = vector;
        let mut evidence = Vec::with_capacity(16);
        let mut failures = Vec::new();
        let mut missing = Vec::new();
        for (index, slot) in slots.iter().enumerate() {
            let state = trits % 3;
            trits /= 3;
            if state == 2 {
                missing.push(slot.stage_key());
                continue;
            }
            let mut record = base[index].clone();
            if state == 1 {
                failures.push(slot.stage_key());
                record.witness.outcome = ChildOutcome::Fail;
                record.witness.record_digest = d(&format!("measured-fail:{index}"));
            }
            evidence.push(record);
        }
        let expected = if !failures.is_empty() {
            CompositeDisposition::Fail
        } else if !missing.is_empty() {
            CompositeDisposition::NotRunIncomplete
        } else {
            CompositeDisposition::Pass
        };
        for mask in 0..4 {
            let mut inputs = evidence.clone();
            if mask & 1 != 0 { inputs.push(base[9].clone()); } // measured lineage failure
            if mask & 2 != 0 { inputs.push(base[10].clone()); } // measured gas replay
            if mask & 1 != 0 { inputs.reverse(); }
            let children: Vec<_> = inputs.iter().map(|row| row.witness.clone()).collect();
            let verdict = evaluate_gate_rb01(&cut, &children, 0).unwrap();
            assert_eq!(verdict.disposition, expected, "vector={vector}, reports={mask}");
            assert_eq!(verdict.acceptance_permitted, expected == CompositeDisposition::Pass);
            assert_eq!(verdict.stop_request.as_ref().map(|stop| &stop.failing_stages),
                (!failures.is_empty()).then_some(&failures));
            assert_eq!(verdict.missing_blocking.iter().map(|row| row.0).collect::<Vec<_>>(), missing);
            for (index, slot) in slots.iter().enumerate() {
                let stage = &verdict.blocking_stages[slot];
                let selected = (!missing.contains(&slot.stage_key())).then_some(&base[index].witness.record_id);
                assert_eq!(stage.selected_record_id.as_ref(), selected);
            }
            assert_eq!(verdict.bd_107_report_attendance_met, mask == 3);
            assert_eq!(verdict.report_stages[&KaRb01R].attendance_met, mask & 1 != 0);
            assert_eq!(verdict.report_stages[&KaRbGasReplay].attendance_met, mask & 2 != 0);
            assert!(!verdict.independent_lineage_claim_allowed);
            assert_eq!(verdict.staff_comparable_gas_claim_allowed, mask & 2 != 0);

            // Deliberately hold back the reader-question witness. Even the
            // fully attended positive composite cannot supply that witness.
            let (qst, extra) = base[11..].split_last().unwrap();
            assert_eq!(qst.witness.gate_id, "GATE-QST-01");
            inputs.extend_from_slice(extra);
            let receipt = evaluate_gate_rb05("matrix", &cut, &inputs, &claims, clean_closure(), true).unwrap();
            assert_eq!(receipt.gate_rb_01_verdict_digest, verdict.verdict_digest);
            assert!(attends(&receipt));
            assert!(!publishable(&receipt, &claims));
            // QST is required by the reader capability only. The other four
            // remain qualified when the common evidence and composite pass.
            let qualified: BTreeSet<_> = receipt.capabilities.iter()
                .filter_map(|(&cap, status)| (status.disposition == CapabilityDisposition::Qualified).then_some(cap))
                .collect();
            assert_eq!(&qualified, if expected == CompositeDisposition::Pass { &without_questions } else { &empty });
            match verdict.disposition {
                CompositeDisposition::Fail => totals[0] += 1,
                CompositeDisposition::NotRunIncomplete => totals[1] += 1,
                CompositeDisposition::Pass => {
                    totals[2] += 1;
                    attended_passes += u32::from(verdict.bd_107_report_attendance_met);
                    inputs.push(qst.clone());
                    let restored = evaluate_gate_rb05("matrix", &cut, &inputs, &claims, clean_closure(), true).unwrap();
                    let qualified: BTreeSet<_> = restored.capabilities.iter()
                        .filter_map(|(&cap, status)| (status.disposition == CapabilityDisposition::Qualified).then_some(cap))
                        .collect();
                    assert_eq!(qualified, claims);
                    assert!(publishable(&restored, &claims));
                }
            }
        }
    }
    assert_eq!(totals, [76_684, 2_044, 4]);
    assert_eq!(attended_passes, 1);
}

#[test]
fn failed_ka_rb_01r_qualifies_replay_not_lineage_and_gas_always_withheld_and_drafts_not_released() {
    let cut = base_cut();
    let ws = full_qualified_m0_witnesses(&cut);
    let claimed = core_claimed();

    let rec = evaluate_gate_rb05("rel-m0-01", &cut, &ws, &claimed, clean_closure(), true).unwrap();
    assert_eq!(rec.outcome, ReleaseOutcome::Pass);
    assert!(attends(&rec));
    assert!(publishable(&rec, &claimed));
    assert_eq!(
        rec.capabilities[&RatebaseCapability::OilIndexReviewReplay].disposition,
        CapabilityDisposition::Qualified
    );
    assert_eq!(
        rec.capabilities[&RatebaseCapability::OilIndependentLineage].disposition,
        CapabilityDisposition::Withheld(WithholdReason::FailedRequiredWitness)
    );
    assert_eq!(
        rec.capabilities[&RatebaseCapability::GasStaffComparableRoe].disposition,
        CapabilityDisposition::Withheld(WithholdReason::M1RebuildRequiredAtM0)
    );
    assert_eq!(
        rec.capabilities[&RatebaseCapability::InternalTotalCapitalRorInterval].disposition,
        CapabilityDisposition::NotReleased
    );
    assert_eq!(
        rec.capabilities[&RatebaseCapability::InternalRevCosScreen].disposition,
        CapabilityDisposition::NotReleased
    );
    assert!(rec.ka_rb_01r_published.attendance_met);
    assert!(rec.ka_rb_gas_published.attendance_met);
    // Claiming lineage (withheld) or empty set refuses publication even though receipt attends!
    let mut bad_claim = claimed.clone();
    bad_claim.insert(RatebaseCapability::OilIndependentLineage);
    assert!(!publishable(&rec, &bad_claim));
    assert!(!publishable(&rec, &BTreeSet::new()));
}

#[test]
fn missing_and_substituted_ceiling_witness_withholds_ceiling_and_blocks_rb01() {
    let cut = base_cut();
    let base: Vec<ReleaseWitness> = full_qualified_m0_witnesses(&cut)
        .into_iter()
        .filter(|rw| !(rw.witness.gate_id == "KA-RB-02" && rw.witness.stage == "M0/movement"))
        .collect();

    // 1. Omit movement -> oil.ceiling_and_screen withheld; receipt NOT-RUN attends, not publishable.
    let r1 = evaluate_gate_rb05("rel-m0-02", &cut, &base, &core_claimed(), clean_closure(), true).unwrap();
    assert_eq!(r1.outcome, ReleaseOutcome::NotRunCutIncomplete);
    assert!(attends(&r1));
    assert!(!publishable(&r1, &core_claimed()));
    assert_eq!(
        r1.capabilities[&RatebaseCapability::OilCeilingAndScreen].disposition,
        CapabilityDisposition::Withheld(WithholdReason::MissingRequiredWitness)
    );

    // 2. Substitute sibling multiplier for movement -> SiblingOrWrongCutWitness!
    let mut ws2 = base.clone();
    let mut sib = rb01_witness(&cut, GateRb01Stage::KaRb02Multiplier, 30, ChildOutcome::Pass);
    sib.witness.offered_slot = Some(GateRb01Stage::KaRb02Movement);
    ws2.push(sib);
    let r2 = evaluate_gate_rb05("rel-m0-02", &cut, &ws2, &core_claimed(), clean_closure(), true).unwrap();
    assert_eq!(
        r2.capabilities[&RatebaseCapability::OilCeilingAndScreen].disposition,
        CapabilityDisposition::Withheld(WithholdReason::SiblingOrWrongCutWitness)
    );
    assert!(!publishable(&r2, &core_claimed()));

    // 3. Wrong-cut movement witness -> SiblingOrWrongCutWitness!
    let mut ws3 = base;
    let mut wrong_cut = rb01_witness(&cut, GateRb01Stage::KaRb02Movement, 31, ChildOutcome::Pass);
    wrong_cut.witness.anchor_id = "anc_9999999999999999".into();
    ws3.push(wrong_cut);
    let r3 = evaluate_gate_rb05("rel-m0-02", &cut, &ws3, &core_claimed(), clean_closure(), true).unwrap();
    assert_eq!(
        r3.capabilities[&RatebaseCapability::OilCeilingAndScreen].disposition,
        CapabilityDisposition::Withheld(WithholdReason::SiblingOrWrongCutWitness)
    );
}

#[test]
fn common_set_fail_and_bdf033_swapped_plan_digest_withhold_all_and_stale_gives_no_attendance() {
    let cut = base_cut();

    // 1. GATE-SEC-01 FAIL -> common set fails -> EVERY releasable capability withheld; FAIL attends, not publishable.
    let mut ws1 = full_qualified_m0_witnesses(&cut);
    ws1.iter_mut()
        .find(|rw| rw.witness.gate_id == "GATE-SEC-01")
        .unwrap()
        .witness
        .outcome = ChildOutcome::Fail;
    let r1 = evaluate_gate_rb05("rel-m0-03", &cut, &ws1, &core_claimed(), clean_closure(), true).unwrap();
    assert_eq!(r1.outcome, ReleaseOutcome::Fail);
    assert!(attends(&r1));
    assert!(!publishable(&r1, &core_claimed()));
    for cap in RatebaseCapability::M0_CORE_CLAIMABLE {
        assert_eq!(
            r1.capabilities[&cap].disposition,
            CapabilityDisposition::Withheld(WithholdReason::CommonSetUnsatisfied),
            "common-set failure must withhold {}",
            cap.id()
        );
    }

    // 2. BDF-033: Swapped GATE-DATA-01 catalogue vs linkcheck plan digest -> FAIL & not publishable.
    let mut ws2 = full_qualified_m0_witnesses(&cut);
    ws2.iter_mut()
        .find(|rw| rw.witness.stage == "M0/linkcheck.weekly")
        .unwrap()
        .catalogue_plan_digest = Some(d("swapped-stale-plan"));
    let r2 = evaluate_gate_rb05("rel-m0-03", &cut, &ws2, &core_claimed(), clean_closure(), true).unwrap();
    assert!(!r2.data_01_plan_digest_matched);
    assert_eq!(r2.outcome, ReleaseOutcome::Fail);
    assert!(!publishable(&r2, &core_claimed()));

    // 3. Stale or invalid receipt gives NO attendance and is never publishable.
    let mut stale_rec = evaluate_gate_rb05(
        "rel-m0-03",
        &cut,
        &full_qualified_m0_witnesses(&cut),
        &core_claimed(),
        clean_closure(),
        true,
    )
    .unwrap();
    stale_rec.stale = true;
    assert!(!attends(&stale_rec));
    assert!(!publishable(&stale_rec, &core_claimed()));
}

#[test]
fn r5_c20_fixtures_a_and_b_isolate_shadow_fa_and_fail_on_in_closure_mutations() {
    let cut = base_cut();
    let baseline_ws = full_qualified_m0_witnesses(&cut);
    let baseline = evaluate_gate_rb05("rel-c20", &cut, &baseline_ws, &core_claimed(), clean_closure(), true).unwrap();

    // Fixture A: seed failed KA-FA-01 (shadow AFUDC) + failed GATE-RESTORE-01 + failed GATE-STORE-01/f.
    // Product receipt stays PASS, publishable, and BIT-IDENTICAL digest!
    let mut fix_a_ws = baseline_ws.clone();
    for (idx, (gid, stg)) in [("KA-FA-01", "M0"), ("GATE-RESTORE-01", "M0"), ("GATE-STORE-01", "f")]
        .into_iter()
        .enumerate()
    {
        let mut w = rb01_witness(&cut, GateRb01Stage::KaRb03, 90 + idx as u64, ChildOutcome::Fail);
        w.witness.gate_id = gid.into();
        w.witness.stage = stg.into();
        fix_a_ws.push(w);
    }
    let rec_a = evaluate_gate_rb05("rel-c20", &cut, &fix_a_ws, &core_claimed(), clean_closure(), true).unwrap();
    assert_eq!(rec_a.outcome, ReleaseOutcome::Pass);
    assert!(publishable(&rec_a, &core_claimed()));
    assert_eq!(
        rec_a.receipt_digest, baseline.receipt_digest,
        "out-of-closure KA-FA-01 / GATE-RESTORE-01 / stage f MUST NOT alter product receipt digest"
    );

    // Fixture B (index & formula mutations): failing KA-RB-02/M0/multiplier or M0/movement
    // fails oil.ceiling_and_screen, fails GATE-RB-01, and withholds publication!
    for mutated_stage in ["M0/multiplier", "M0/movement"] {
        let mut fix_b_ws = baseline_ws.clone();
        fix_b_ws
            .iter_mut()
            .find(|rw| rw.witness.gate_id == "KA-RB-02" && rw.witness.stage == mutated_stage)
            .unwrap()
            .witness
            .outcome = ChildOutcome::Fail;
        let rec_b = evaluate_gate_rb05("rel-c20", &cut, &fix_b_ws, &core_claimed(), clean_closure(), true).unwrap();
        assert_eq!(rec_b.outcome, ReleaseOutcome::Fail);
        assert_eq!(rec_b.gate_rb_01_disposition, CompositeDisposition::Fail);
        assert_eq!(
            rec_b.capabilities[&RatebaseCapability::OilCeilingAndScreen].disposition,
            CapabilityDisposition::Withheld(WithholdReason::FailedRequiredWitness)
        );
        assert!(!publishable(&rec_b, &core_claimed()));
    }
}

fn product_graph() -> BTreeMap<String, ClosureNode> {
    let node = |r: &str, labels: &[&str], deps: &[&str]| {
        (
            r.to_owned(),
            ClosureNode {
                external_ref: r.to_owned(),
                labels: labels.iter().map(|s| (*s).to_owned()).collect(),
                depends_on: deps.iter().map(|s| (*s).to_owned()).collect(),
            },
        )
    };
    // Representative BD-240 product closure containing all 15 upstream Ratebase/spine beads (zero WP-17/18/19/20/06).
    BTreeMap::from([
        node("BD-240", &["m0", "wp-30"], &["BD-236", "BD-103", "BD-099", "BD-096", "BD-086", "BD-083", "BD-082", "BD-080", "BD-079", "BD-078", "BD-077", "BD-076", "BD-049", "BD-042", "BD-019"]),
        node("BD-236", &["m0", "wp-30"], &["BD-097"]),
        node("BD-097", &["m0", "wp-16"], &["BD-017"]),
        node("BD-103", &["m0", "wp-00"], &[]),
        node("BD-099", &["m0", "wp-05"], &["BD-049"]),
        node("BD-096", &["m0", "wp-16"], &["BD-017"]),
        node("BD-086", &["m0", "wp-15"], &[]),
        node("BD-083", &["m0", "wp-15"], &[]),
        node("BD-082", &["m0", "wp-15"], &[]),
        node("BD-080", &["m0", "wp-15"], &[]),
        node("BD-079", &["m0", "wp-15"], &[]),
        node("BD-078", &["m0", "wp-15"], &[]),
        node("BD-077", &["m0", "wp-15"], &[]),
        node("BD-076", &["m0", "wp-15"], &[]),
        node("BD-049", &["m0", "wp-05"], &["BD-017"]),
        node("BD-042", &["m0", "wp-04"], &[]),
        node("BD-019", &["m0", "wp-02"], &[]),
        node("BD-017", &["m0", "wp-02"], &[]),
        // Out-of-closure forbidden nodes present in the wider graph:
        node("BD-090", &["m0", "wp-17"], &[]),
        node("BD-091", &["m0", "wp-17"], &[]),
        node("BD-056", &["m0", "wp-05"], &[]),
        node("BD-067", &["m0", "wp-06"], &[]),
        node("BD-999", &["m2", "frankensim"], &[]),
    ])
}

#[test]
fn publication_requires_a_checked_dag_and_binds_only_its_reachable_edges() {
    let cut = base_cut();
    let witnesses = full_qualified_m0_witnesses(&cut);
    let claimed = core_claimed();
    let evaluate = |check| evaluate_gate_rb05("proof", &cut, &witnesses, &claimed, check, true).unwrap();
    let clean = evaluate(clean_closure());
    assert!(publishable(&clean, &claimed));
    let mut graph = product_graph();
    graph.get_mut("BD-240").unwrap().depends_on.reverse();
    graph.get_mut("BD-090").unwrap().depends_on.push("BD-090".into());
    let reordered = check_product_closure("BD-240", &graph);
    assert_eq!(evaluate(reordered).receipt_digest, clean.receipt_digest);
    graph.get_mut("BD-083").unwrap().depends_on.push("BD-017".into());
    let changed = check_product_closure("BD-240", &graph);
    assert_eq!(changed.closure_count_excluding_root, 17);
    assert_ne!(changed.graph_digest(), clean.closure_check.graph_digest());
    assert_ne!(evaluate(changed).receipt_digest, clean.receipt_digest);

    for (from, to) in [("BD-240", "BD-240"), ("BD-017", "BD-240"), ("BD-017", "BD-097")] {
        let mut cyclic = graph.clone();
        cyclic.get_mut(from).unwrap().depends_on.push(to.into());
        let mut rejected = check_product_closure("BD-240", &cyclic);
        assert!(!rejected.passed);
        assert!(rejected.graph_digest().is_none());
        assert_eq!(evaluate(rejected.clone()).outcome, ReleaseOutcome::Fail);
        rejected.forbidden_nodes.clear();
        rejected.passed = true;
        assert!(!publishable(&evaluate(rejected), &claimed));
    }
    let mut altered = clean_closure();
    altered.closure_count_excluding_root += 1;
    assert!(!publishable(&evaluate(altered), &claimed));
    let mut asserted = ClosureCheckResult::unverified(vec![]);
    asserted.passed = true;
    asserted.closure_count_excluding_root = 17;
    assert!(!publishable(&evaluate(asserted), &claimed));
}

#[test]
fn product_closure_firewall_rejects_bd090_bd091_stamp_ebb_and_frankensim() {
    let base_graph = product_graph();

    let clean_chk = check_product_closure("BD-240", &base_graph);
    assert!(clean_chk.passed && clean_chk.closure_count_excluding_root == 17, "{clean_chk:?}");

    // Keep all positive product witnesses fixed. Losing the graph alone
    // must prevent publication even if every measured child still passes.
    let mut empty = base_graph.clone();
    empty.get_mut("BD-240").unwrap().depends_on.clear();
    let mut missing = base_graph.clone();
    missing.remove("BD-017");
    let mut mismatched = base_graph.clone();
    mismatched.get_mut("BD-017").unwrap().external_ref = "BD-018".into();
    let cut = base_cut();
    let witnesses = full_qualified_m0_witnesses(&cut);
    let claimed = core_claimed();
    for (graph, diagnostic) in [
        (empty, "empty_closure:BD-240"),
        (missing, "missing_node:BD-017"),
        (mismatched, "mismatched_node:BD-017"),
    ] {
        let checked = check_product_closure("BD-240", &graph);
        assert!(!checked.passed);
        assert!(checked.forbidden_nodes.iter().any(|reason| reason == diagnostic));
        let receipt = evaluate_gate_rb05("closure", &cut, &witnesses, &claimed, checked, true).unwrap();
        assert_eq!(receipt.gate_rb_01_disposition, CompositeDisposition::Pass);
        assert!(attends(&receipt));
        assert!(!publishable(&receipt, &claimed));
        assert!(receipt.capabilities.values().all(|cap| cap.disposition != CapabilityDisposition::Qualified));
    }

    // 1. Direct edge to BD-090 (shadow executor) -> MUST FAIL firewall.
    let mut g_090 = base_graph.clone();
    g_090.get_mut("BD-240").unwrap().depends_on.push("BD-090".into());
    let chk_090 = check_product_closure("BD-240", &g_090);
    assert!(!chk_090.passed && chk_090.forbidden_nodes.iter().any(|n| n == "BD-090"));

    // 2. Transitive edge through BD-236 to BD-091 (Stamp / WP-17) -> MUST FAIL firewall (PR2 B04).
    let mut g_091 = base_graph.clone();
    g_091.get_mut("BD-236").unwrap().depends_on.push("BD-091".into());
    let chk_091 = check_product_closure("BD-240", &g_091);
    assert!(!chk_091.passed && chk_091.forbidden_nodes.iter().any(|n| n == "BD-091"));

    // 3. Transitive edge to WP-06 EBB (BD-067), keyed BD-056, or frankensim -> MUST FAIL firewall.
    for (target, via) in [("BD-067", "BD-049"), ("BD-056", "BD-049"), ("BD-999", "BD-097")] {
        let mut g_bad = base_graph.clone();
        g_bad.get_mut(via).unwrap().depends_on.push(target.into());
        let chk_bad = check_product_closure("BD-240", &g_bad);
        assert!(
            !chk_bad.passed && chk_bad.forbidden_nodes.iter().any(|n| n == target),
            "edge to `{target}` must fail closure firewall: {chk_bad:?}"
        );
    }

    // 4. When `.beads/issues.jsonl` is present in the checkout (full repo/CI), verify live BD-240 closure too!
    let beads_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join(".beads/issues.jsonl");
    if let Ok(jsonl) = std::fs::read_to_string(&beads_path) {
        let mut id_to_ref: BTreeMap<String, String> = BTreeMap::new();
        let mut raw_rows: Vec<(String, String, Vec<String>, Vec<String>)> = Vec::new();
        for line in jsonl.lines().filter(|l| !l.trim().is_empty()) {
            let Ok(val) = fpline_formats::json::parse(line.as_bytes()) else { continue };
            let Some(id) = val.get("id").and_then(|v| v.as_str()).map(ToOwned::to_owned) else { continue };
            let ext = val.get("external_ref").and_then(|v| v.as_str()).unwrap_or(&id).to_owned();
            let labels = val
                .get("labels")
                .and_then(|v| match v {
                    fpline_formats::json::Value::Array(a) => Some(
                        a.iter().filter_map(|x| x.as_str().map(ToOwned::to_owned)).collect::<Vec<_>>(),
                    ),
                    _ => None,
                })
                .unwrap_or_default();
            let deps = val
                .get("dependencies")
                .and_then(|v| match v {
                    fpline_formats::json::Value::Array(a) => Some(
                        a.iter()
                            .filter_map(|d| d.get("depends_on_id").and_then(|x| x.as_str()).map(ToOwned::to_owned))
                            .collect::<Vec<_>>(),
                    ),
                    _ => None,
                })
                .unwrap_or_default();
            id_to_ref.insert(id.clone(), ext.clone());
            raw_rows.push((id, ext, labels, deps));
        }
        let mut live_graph: BTreeMap<String, ClosureNode> = BTreeMap::new();
        for (_, ext, labels, deps) in raw_rows {
            let dep_refs = deps.into_iter().map(|did| id_to_ref.get(&did).cloned().unwrap_or(did)).collect();
            live_graph.insert(ext.clone(), ClosureNode { external_ref: ext, labels, depends_on: dep_refs });
        }
        let live_chk = check_product_closure("BD-240", &live_graph);
        assert!(live_chk.passed && live_chk.closure_count_excluding_root >= 60, "{live_chk:?}");
    }
}

#[test]
fn public_rendition_and_permutation_invariance() {
    let cut = base_cut();
    let ws = full_qualified_m0_witnesses(&cut);
    let rec1 = evaluate_gate_rb05("rel-pub", &cut, &ws, &core_claimed(), clean_closure(), true).unwrap();

    // Reversing witness order yields bit-identical canonical bytes & digest.
    let mut ws_rev = ws;
    ws_rev.reverse();
    let rec2 = evaluate_gate_rb05("rel-pub", &cut, &ws_rev, &core_claimed(), clean_closure(), true).unwrap();
    assert_eq!(rec1.canonical_bytes(), rec2.canonical_bytes());
    assert_eq!(rec1.receipt_digest, rec2.receipt_digest);

    // Default unnamed public rendition succeeds.
    let ok = render_public_summary(&PublicRenditionRequest {
        receipt: &rec1,
        unnamed_system_id: "SYS-LIQ-2",
        unnamed_operator_id: "OPID-A",
        summary_text: "Screen-only oil index and ceiling conformance summary.",
        owner_naming_approved: false,
        asserted_flags: BTreeMap::new(),
    })
    .expect("unnamed summary must succeed");
    assert!(ok.contains("SYS-LIQ-2") && ok.contains("OPID-A"));

    // Naming real pipeline or CID without owner approval refuses 346 RealPipelineNamed.
    let err_name = render_public_summary(&PublicRenditionRequest {
        receipt: &rec1,
        unnamed_system_id: "SYS-LIQ-2",
        unnamed_operator_id: "OPID-A",
        summary_text: "SFPP C001060 July 2026 ceiling summary",
        owner_naming_approved: false,
        asserted_flags: BTreeMap::new(),
    })
    .unwrap_err();
    assert_eq!(err_name.refusal_code(), 346);
    assert!(matches!(err_name, PublicRenditionError::RealPipelineNamed { .. }));

    // Pass 7A: 346 also catches sub-docket FERC tokens (IS20-100-000, rp20-1234-001) and real names in
    // unnamed_system_id, unnamed_operator_id, or release_id!
    let err_subdocket = render_public_summary(&PublicRenditionRequest {
        receipt: &rec1,
        unnamed_system_id: "SYS-LIQ-2",
        unnamed_operator_id: "OPID-A",
        summary_text: "Derived from docket IS20-100-000 filing.",
        owner_naming_approved: false,
        asserted_flags: BTreeMap::new(),
    })
    .unwrap_err();
    assert_eq!(err_subdocket.refusal_code(), 346);

    let err_sys_field = render_public_summary(&PublicRenditionRequest {
        receipt: &rec1,
        unnamed_system_id: "Keystone-Main",
        unnamed_operator_id: "OPID-A",
        summary_text: "Clean text",
        owner_naming_approved: false,
        asserted_flags: BTreeMap::new(),
    })
    .unwrap_err();
    assert_eq!(err_sys_field.refusal_code(), 346);

    let err_op_field = render_public_summary(&PublicRenditionRequest {
        receipt: &rec1,
        unnamed_system_id: "SYS-LIQ-2",
        unnamed_operator_id: "Kinder Morgan",
        summary_text: "Clean text",
        owner_naming_approved: false,
        asserted_flags: BTreeMap::new(),
    })
    .unwrap_err();
    assert_eq!(err_op_field.refusal_code(), 346);

    let mut rec_named_rel = rec1.clone();
    rec_named_rel.release_id = "rel-rp20-1234-001".into();
    let err_rel_field = render_public_summary(&PublicRenditionRequest {
        receipt: &rec_named_rel,
        unnamed_system_id: "SYS-LIQ-2",
        unnamed_operator_id: "OPID-A",
        summary_text: "Clean text",
        owner_naming_approved: false,
        asserted_flags: BTreeMap::new(),
    })
    .unwrap_err();
    assert_eq!(err_rel_field.refusal_code(), 346);

    // Pass 7A: Missing root fails closed in check_product_closure.
    let missing_root = check_product_closure("BD-240", &BTreeMap::new());
    assert!(!missing_root.passed);
    assert_eq!(missing_root.forbidden_nodes, vec!["missing_root:BD-240".to_owned()]);

    // Pass 7A: Claiming an internal M0 draft or M1-only capability fails the release cut cleanly.
    let mut bad_claim = core_claimed();
    bad_claim.insert(RatebaseCapability::InternalRevCosScreen);
    let rec_bad_claim =
        evaluate_gate_rb05("rel-draft", &cut, &full_qualified_m0_witnesses(&cut), &bad_claim, clean_closure(), true)
            .unwrap();
    assert_eq!(rec_bad_claim.outcome, ReleaseOutcome::Fail);
    assert!(!publishable(&rec_bad_claim, &bad_claim));

    // Pass 7A: Mismatched filing_cohort_digest on extra common witness is rejected.
    let mut ws_bad_cohort = full_qualified_m0_witnesses(&cut);
    for rw in &mut ws_bad_cohort {
        if rw.witness.gate_id == "GATE-SEC-01" {
            rw.witness.filing_cohort_digest = hash(b"wrong-cohort");
        }
    }
    let rec_bad_cohort =
        evaluate_gate_rb05("rel-cohort", &cut, &ws_bad_cohort, &core_claimed(), clean_closure(), true).unwrap();
    assert!(!rec_bad_cohort.common_set_satisfied);
    assert!(rec_bad_cohort.common_set_missing.contains(&"GATE-SEC-01"));

    // Asserting any D-02 hard-false flag refuses 307 FlagAssertion.
    let protected_flag = fpline_ratebase::gate_rb05::hard_false_flags()[9].clone();
    let err_flag = render_public_summary(&PublicRenditionRequest {
        receipt: &rec1,
        unnamed_system_id: "SYS-LIQ-2",
        unnamed_operator_id: "OPID-A",
        summary_text: "Unnamed summary",
        owner_naming_approved: false,
        asserted_flags: BTreeMap::from([(protected_flag, true)]),
    })
    .unwrap_err();
    assert_eq!(err_flag.refusal_code(), 307);
    assert!(matches!(err_flag, PublicRenditionError::FlagAssertion { .. }));
}

#[test]
fn an_unmeasured_closure_is_not_run_while_a_reported_or_foreign_closure_fails() {
    use fpline_ratebase::gate_rb05::GateRb05Error;
    let cut = base_cut();
    let witnesses = full_qualified_m0_witnesses(&cut);
    let claimed = core_claimed();
    let evaluate = |check| evaluate_gate_rb05("rel-closure", &cut, &witnesses, &claimed, check, true).unwrap();

    // Control: the checked graph, with every in-closure witness passing.
    let clean = evaluate(clean_closure());
    assert_eq!(clean.outcome, ReleaseOutcome::Pass);
    assert!(clean.common_set_missing.is_empty() && clean.common_set_failed.is_empty());

    // No graph measured: fpline-service passes this for "deferred_to_tracker_ci_gate" and
    // "missing_candidate_graph" (gate_verbs.rs). It is pending evidence, not a measured failure.
    let pending = evaluate(ClosureCheckResult::unverified(vec![]));
    assert_eq!(pending.outcome, ReleaseOutcome::NotRunCutIncomplete);
    assert_eq!(pending.common_set_missing, ["BD-240/closure"]);
    assert!(pending.common_set_failed.is_empty());
    assert!(!pending.common_set_satisfied && !pending.closure_check.passed);
    assert!(attends(&pending));
    assert!(!publishable(&pending, &claimed));
    for cap in RatebaseCapability::M0_CORE_CLAIMABLE {
        assert_eq!(pending.capabilities[&cap].disposition,
            CapabilityDisposition::Withheld(WithholdReason::CommonSetUnsatisfied), "{}", cap.id());
    }
    assert_ne!(pending.receipt_digest, clean.receipt_digest);

    // An adverse report, and an empty result for another root, are measured closure failures.
    let mut foreign = ClosureCheckResult::unverified(vec![]);
    foreign.root = "BD-241".into();
    for check in [ClosureCheckResult::unverified(vec!["negative_report".into()]), foreign] {
        let failed = evaluate(check);
        assert_eq!(failed.outcome, ReleaseOutcome::Fail);
        assert_eq!(failed.common_set_failed, ["BD-240/closure"]);
        assert!(failed.common_set_missing.is_empty());
        assert!(attends(&failed));
        assert!(!publishable(&failed, &claimed));
        for cap in RatebaseCapability::M0_CORE_CLAIMABLE {
            assert_eq!(failed.capabilities[&cap].disposition,
                CapabilityDisposition::Withheld(WithholdReason::ClosureFirewallViolation), "{}", cap.id());
        }
    }

    // A blank release id is refused before any witness is read.
    for id in ["", " \t"] {
        assert_eq!(evaluate_gate_rb05(id, &cut, &witnesses, &claimed, clean_closure(), true).unwrap_err(),
            GateRb05Error::InvalidRelease("release_id must not be empty"));
    }
}
