#![forbid(unsafe_code)]
//! `BD-043` pre-registered mutation & fault-injection framework and `FaultLibrary` (V-10)
//! unit, metamorphic, golden, consumer-registration, `BDF-061`, and E2E tests.
//!
//! Zero protected D-02 flag names or retired aliases appear as source literals.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_core::Digest;
use fpline_core::hash::hash;
use fpline_coupon::metamorphic::DeterministicRng;
use fpline_coupon::mutation::{
    AggregateOnlyDiagnostic, AttributionDisposition, ConceptAttributionInput, ControlId,
    FaultLibrary, GATE_RB_04_BASE_TRIALS, GATE_RB_04_ID, GateRb04FixturePins,
    IndependentLocatorProof, LibraryRegistry, MutationClassEntry, MutationError, MutationKind,
    MutationLibrary, MutationRunner, RequiredInputKind, TrialOutcome, d11_gate_rb04_entries,
    derive_trial_seed, digest_label, evaluate_c2_c3_attribution, pr3_consumer_extension_entries,
    required_input_direct_control_entries,
};
use fpline_coupon::runner::{ClaimKind, CompositeGateReceipt};
use fpline_object::CasStore;

fn temp_cas(tag: &str) -> CasStore {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let p: PathBuf = std::env::temp_dir().join(format!(
        "fpline_bd043_{tag}_{}_{:x}",
        std::process::id(),
        nanos & 0xFFFF_FFFF
    ));
    fs::create_dir_all(&p).expect("create temp cas dir");
    CasStore::open(&p).expect("open CasStore")
}

fn sample_pins() -> GateRb04FixturePins {
    GateRb04FixturePins {
        form6_workpaper: digest_label("fixture:rm26_6_form6_workpaper_v1"),
        form2_page520: digest_label("fixture:ka_rb_04_page520_v1"),
        tariff_ceiling: digest_label("fixture:ka_rb_02_movement_v1"),
        bls_multipliers: digest_label("fixture:ka_rb_02_multiplier_v1"),
    }
}

fn build_d11_library() -> MutationLibrary {
    MutationLibrary::build(
        "gate-rb-04-m0-v1",
        digest_label("candidate:m0-cut-01"),
        digest_label("registry:m0-v1"),
        d11_gate_rb04_entries(sample_pins()),
    )
    .expect("build D-11 12-class library")
}

fn mk_caught_trial(lib: &MutationLibrary, class_id: &str, trial_idx: u32, filer: &str, headline_unchanged: bool) -> TrialOutcome {
    let entry = lib.get(class_id).expect("class exists");
    let seed = derive_trial_seed(lib.library_digest(), class_id, trial_idx);
    let mut outcomes = BTreeMap::new();
    outcomes.insert(entry.controls[0].as_str().to_owned(), true);
    TrialOutcome {
        class_id: class_id.to_owned(),
        trial_idx,
        seed,
        original_digest: digest_label("orig:panel"),
        mutated_digest: hash(format!("mut:{class_id}:{seed}").as_bytes()),
        applicable: true,
        affected_filers: vec![filer.to_owned()],
        affected_fields: vec!["payload".to_owned()],
        before_value: "baseline".to_owned(),
        after_value: "corrupted".to_owned(),
        control_outcomes: outcomes,
        headline_unchanged,
        output_summary: if headline_unchanged {
            "headline_identical_caught_by_direct_control".to_owned()
        } else {
            "headline_changed".to_owned()
        },
    }
}

fn build_all_808_passing_trials(lib: &MutationLibrary) -> Vec<TrialOutcome> {
    let mut out = Vec::with_capacity(GATE_RB_04_BASE_TRIALS as usize);
    for entry in lib.entries() {
        for ti in 0..entry.trials {
            let filer = format!("C{:06}", (ti % 195) + 1);
            let headline_unchanged = entry.class_id == "rb04.sto.cross_entity_mismatch_5pct";
            out.push(mk_caught_trial(lib, &entry.class_id, ti, &filer, headline_unchanged));
        }
    }
    out
}

#[test]
fn register_then_run() {
    let lib = build_d11_library();
    let registry = LibraryRegistry::new();
    // Unregistered library MUST refuse to start trials!
    let err = MutationRunner::evaluate_trials(&registry, lib.library_digest(), Vec::new())
        .expect_err("unregistered library must refuse");
    assert!(matches!(err, MutationError::UnregisteredLibrary(_)));

    // Register in real FMT-CAS-1 CasStore, then evaluate all 808 trials.
    let mut cas = temp_cas("reg_run");
    let mut reg_mut = LibraryRegistry::new();
    let registered = reg_mut.register_in_cas(&mut cas, lib.clone()).expect("register in CAS");
    assert_eq!(registered.entry_count, 12);
    assert!(reg_mut.is_registered(lib.library_digest()));

    let trials = build_all_808_passing_trials(&lib);
    assert_eq!(trials.len() as u64, GATE_RB_04_BASE_TRIALS);
    let report = MutationRunner::evaluate_trials(&reg_mut, lib.library_digest(), trials)
        .expect("evaluate registered 808 trials");
    assert!(report.passed);
    assert_eq!(report.binding_classes_total, 12);
    assert_eq!(report.binding_classes_passed, 12);
    assert_eq!(report.binding_applicable_total, 808);
    assert_eq!(report.binding_detected_total, 808);
    assert_eq!(report.binding_missed_total, 0);
    assert_eq!(report.macro_average_diagnostic_ppm, 1_000_000);
    assert_eq!(
        report.per_class["rb04.sto.cross_entity_mismatch_5pct"].caught_with_headline_unchanged,
        200
    );
    assert!(report.verify_against_library(&registered).is_ok());

    // GateChildReceipt bridges cleanly into CompositeGateReceipt (A-10: K ∧ R/P/F).
    let child = report.to_gate_child_receipt("gtr_rb04_001", GATE_RB_04_ID);
    assert!(child.passed);
    assert_eq!(child.claim_kind, ClaimKind::KnownAnswer);
    assert_eq!(child.denominator_passed, 808);
    assert_eq!(child.denominator_total, 808);
    assert!(
        CompositeGateReceipt::compose("GATE-RB-01", vec![child.clone()]).is_err(),
        "A-10 forbids umbrella composite without companion F/P/R leg"
    );
    let r_sibling = fpline_coupon::runner::GateChildReceipt {
        gtr_id: "gtr_rb01_reconcile_001".to_owned(),
        gate_id: "KA-RB-03".to_owned(),
        claim_kind: ClaimKind::Reconciliation,
        oracle_id: None,
        oracle_version: None,
        oracle_record_digest: None,
        passed: true,
        measured_display: "6/6 reconciled".to_owned(),
        expected_display: "6/6 reconciled".to_owned(),
        max_error_display: "0".to_owned(),
        denominator_passed: 6,
        denominator_total: 6,
        is_target_placeholder: false,
    };
    let comp = CompositeGateReceipt::compose("GATE-RB-01", vec![child.clone(), r_sibling.clone()])
        .expect("compose K ∧ R");
    assert!(comp.passed);
    let mut failed_k = child;
    failed_k.passed = false;
    failed_k.denominator_passed = 807;
    let comp_fail =
        CompositeGateReceipt::compose("GATE-RB-01", vec![failed_k, r_sibling]).expect("compose fail");
    assert!(!comp_fail.passed, "passing R leg must never mask failing K leg");
}

#[test]
fn deterministic_one_trial() {
    let mut cas = temp_cas("det_one");
    let lib = build_d11_library();
    let mut reg = LibraryRegistry::new();
    reg.register_in_cas(&mut cas, lib.clone()).expect("register");

    let mut trials = build_all_808_passing_trials(&lib);
    // Remove direct control catch on one deterministic class while keeping headline unchanged!
    let target = trials
        .iter_mut()
        .find(|t| t.class_id == "rb04.det.base_year_2018")
        .expect("det trial");
    target.control_outcomes.clear();
    target.headline_unchanged = true;

    let report = MutationRunner::evaluate_trials(&reg, lib.library_digest(), trials).expect("eval");
    assert!(!report.passed, "1 missed deterministic trial must fail gate");
    assert_eq!(report.binding_classes_passed, 11);
    assert_eq!(report.binding_missed_total, 1);
    let sum = &report.per_class["rb04.det.base_year_2018"];
    assert!(!sum.passed);
    assert_eq!(sum.missed, 1);
    assert_eq!(sum.missed_seeds.len(), 1);
    let attr = report
        .attributed_trials
        .iter()
        .find(|a| a.class_id == "rb04.det.base_year_2018")
        .unwrap();
    assert_eq!(attr.decision_str(), "missed");
    assert_eq!(attr.fault_control_str(), "missed");
}

#[test]
fn stochastic_199_of_200_fails() {
    let mut cas = temp_cas("sto_199");
    let lib = build_d11_library();
    let mut reg = LibraryRegistry::new();
    reg.register_in_cas(&mut cas, lib.clone()).expect("register");

    let mut trials = build_all_808_passing_trials(&lib);
    let miss_trial = trials
        .iter_mut()
        .find(|t| t.class_id == "rb04.sto.duplicate_rows_5" && t.trial_idx == 137)
        .expect("trial 137");
    let miss_seed = miss_trial.seed;
    miss_trial.control_outcomes.insert("ctrl.duplicate_key".to_owned(), false);

    let report = MutationRunner::evaluate_trials(&reg, lib.library_digest(), trials).expect("eval");
    assert!(!report.passed, "199/200 (1 miss) must fail class and gate");
    let sum = &report.per_class["rb04.sto.duplicate_rows_5"];
    assert!(!sum.passed);
    assert_eq!(sum.applicable, 200);
    assert_eq!(sum.detected_by_registered_control, 199);
    assert_eq!(sum.missed, 1);
    assert_eq!(sum.missed_seeds, vec![(137, miss_seed)]);
    assert_eq!(report.binding_detected_total, 807);
    assert_eq!(report.binding_applicable_total, 808);
    // Affected filer marked non-conforming!
    let filer_id = format!("C{:06}", 137 + 1); // filer 137 of 195, numbered from 1
    assert!(!report.per_filer[&filer_id].conforming);
}

#[test]
fn applicability_excludes() {
    let mut cas = temp_cas("app_excl");
    let lib = build_d11_library();
    let mut reg = LibraryRegistry::new();
    reg.register_in_cas(&mut cas, lib.clone()).expect("register");

    let mut trials = build_all_808_passing_trials(&lib);
    let mut excluded_seeds = Vec::new();
    for t in trials
        .iter_mut()
        .filter(|t| t.class_id == "rb04.sto.silent_omission_10pct" && t.trial_idx < 15)
    {
        t.applicable = false;
        t.control_outcomes.clear();
        excluded_seeds.push((t.trial_idx, t.seed));
    }

    let report = MutationRunner::evaluate_trials(&reg, lib.library_digest(), trials).expect("eval");
    assert!(report.passed, "185/185 applicable must pass while logging 15 non-applicable");
    let sum = &report.per_class["rb04.sto.silent_omission_10pct"];
    assert_eq!(sum.total_executed, 200);
    assert_eq!(sum.applicable, 185);
    assert_eq!(sum.non_applicable, 15);
    assert_eq!(sum.detected_by_registered_control, 185);
    assert_eq!(sum.non_applicable_seeds, excluded_seeds);
}

#[test]
fn control_attribution() {
    let mut cas = temp_cas("ctrl_attr");
    let lib = build_d11_library();
    let mut reg = LibraryRegistry::new();
    reg.register_in_cas(&mut cas, lib.clone()).expect("register");

    let mut trials = build_all_808_passing_trials(&lib);
    // Caught ONLY by an unregistered aggregate check -> MUST count as `missed` for direct control!
    let t = trials
        .iter_mut()
        .find(|t| t.class_id == "rb04.sto.scale_1000x_2024_bbl_miles" && t.trial_idx == 7)
        .unwrap();
    t.control_outcomes.clear();
    t.control_outcomes.insert("unregistered.aggregate_only_check".to_owned(), true);

    let report = MutationRunner::evaluate_trials(&reg, lib.library_digest(), trials).expect("eval");
    assert!(!report.passed, "unregistered control catch must count as missed");
    let sum = &report.per_class["rb04.sto.scale_1000x_2024_bbl_miles"];
    assert_eq!(sum.detected_by_registered_control, 199);
    assert_eq!(sum.missed, 1);
    assert_eq!(sum.unregistered_only_seeds.len(), 1);
    assert_eq!(sum.unregistered_only_seeds[0].2, "unregistered.aggregate_only_check");
}

#[test]
fn macro_average_diagnostic() {
    // D-11 F43 loophole check: 8 classes at 100% + 4 stochastic classes at 40% (80/200)
    // yields equal-weight macro-average = (8*1.0 + 4*0.4)/12 = 0.80 (800_000 ppm),
    // yet the gate MUST FAIL!
    let mut cas = temp_cas("macro_f43");
    let lib = build_d11_library();
    let mut reg = LibraryRegistry::new();
    reg.register_in_cas(&mut cas, lib.clone()).expect("register");

    let mut trials = build_all_808_passing_trials(&lib);
    for t in &mut trials {
        if t.class_id.starts_with("rb04.sto.") && t.trial_idx >= 80 {
            t.control_outcomes.clear();
        }
    }
    let report = MutationRunner::evaluate_trials(&reg, lib.library_digest(), trials).expect("eval");
    assert_eq!(report.binding_classes_total, 12);
    assert_eq!(report.binding_classes_passed, 8);
    assert_eq!(report.macro_average_diagnostic_ppm, 800_000);
    assert!(
        !report.passed,
        "D-11 F43: 80% macro-average with 4 classes at 40% must FAIL gate"
    );
}

#[test]
fn library_digest_changes() {
    let mut cas = temp_cas("inv_coup_06");
    let base_entries = d11_gate_rb04_entries(sample_pins());
    let lib1 = MutationLibrary::build(
        "gate-rb-04-m0-v1",
        digest_label("candidate:m0-cut-01"),
        digest_label("registry:m0-v1"),
        base_entries.clone(),
    )
    .unwrap();
    let mut mutated_entries = base_entries;
    mutated_entries[0].applicability = "narrowed post-hoc applicability predicate".to_owned();
    let lib2 = MutationLibrary::build(
        "gate-rb-04-m0-v1",
        digest_label("candidate:m0-cut-01"),
        digest_label("registry:m0-v1"),
        mutated_entries,
    )
    .unwrap();
    assert_ne!(lib1.library_digest(), lib2.library_digest());

    let mut reg = LibraryRegistry::new();
    let r1 = reg.register_in_cas(&mut cas, lib1.clone()).unwrap();
    let r2 = reg.register_in_cas(&mut cas, lib2).unwrap();
    let report1 = MutationRunner::evaluate_trials(&reg, r1.library_digest, build_all_808_passing_trials(&lib1))
        .unwrap();
    assert!(report1.verify_against_library(&r1).is_ok());
    let inv = report1.verify_against_library(&r2).expect_err("INV-COUP-06 must invalidate old receipt");
    assert!(matches!(inv, MutationError::ReceiptInvalidated { .. }));
}

#[test]
fn metamorphic_seed_replay_permutation_and_exploratory_independence() {
    let mut cas = temp_cas("meta");
    let lib = build_d11_library();
    let mut reg = LibraryRegistry::new();
    reg.register_in_cas(&mut cas, lib.clone()).unwrap();

    // 1. Seed replay is bit-identical.
    for entry in lib.entries() {
        let s1 = derive_trial_seed(lib.library_digest(), &entry.class_id, 0);
        let s2 = derive_trial_seed(lib.library_digest(), &entry.class_id, 0);
        assert_eq!(s1, s2);
    }

    // 2. Permuting trial execution order leaves report_digest, per_class, and per_filer identical.
    let base_trials = build_all_808_passing_trials(&lib);
    let base_rep = MutationRunner::evaluate_trials(&reg, lib.library_digest(), base_trials.clone()).unwrap();
    let mut shuffled = base_trials.clone();
    let mut rng = DeterministicRng::seeded(0xBD04_3000_0001);
    rng.shuffle(&mut shuffled);
    let shuf_rep = MutationRunner::evaluate_trials(&reg, lib.library_digest(), shuffled).unwrap();
    assert_eq!(base_rep.report_digest, shuf_rep.report_digest);
    assert_eq!(base_rep.per_class, shuf_rep.per_class);
    assert_eq!(base_rep.per_filer, shuf_rep.per_filer);

    // 3. Adding an exploratory class that misses does NOT change binding pass/fail!
    let mut with_exp = d11_gate_rb04_entries(sample_pins());
    with_exp.push(MutationClassEntry {
        class_id: "rb04.exp.synthetic_outlier".to_owned(),
        description: "Non-binding exploratory outlier diagnostic".to_owned(),
        kind: MutationKind::Exploratory,
        trials: 1,
        seed_rule: "keyed_blake3".to_owned(),
        applicability: "diagnostic only".to_owned(),
        fixture_digest: sample_pins().form6_workpaper,
        capture_record_id: "oracle:exp".to_owned(),
        inputs: vec![RequiredInputKind::Form6],
        controls: vec![ControlId::new("ctrl.exp_outlier")],
        ka_check: None,
        expected_refusal_code: None,
        in_gate_rb04_denominator: false,
        owner_bead: "BD-043".to_owned(),
    });
    let exp_lib = MutationLibrary::build(
        "gate-rb-04-with-exp",
        digest_label("candidate:m0-cut-01"),
        digest_label("registry:m0-v1"),
        with_exp,
    )
    .unwrap();
    reg.register_in_cas(&mut cas, exp_lib.clone()).unwrap();
    let mut exp_trials = build_all_808_passing_trials(&lib);
    exp_trials.push(TrialOutcome {
        class_id: "rb04.exp.synthetic_outlier".to_owned(),
        trial_idx: 0,
        seed: derive_trial_seed(exp_lib.library_digest(), "rb04.exp.synthetic_outlier", 0),
        original_digest: digest_label("orig"),
        mutated_digest: digest_label("mut"),
        applicable: true,
        affected_filers: vec!["C000001".to_owned()],
        affected_fields: vec!["x".to_owned()],
        before_value: "1".to_owned(),
        after_value: "2".to_owned(),
        control_outcomes: BTreeMap::new(), // Missed exploratory trial!
        headline_unchanged: true,
        output_summary: "exploratory miss".to_owned(),
    });
    let exp_rep = MutationRunner::evaluate_trials(&reg, exp_lib.library_digest(), exp_trials).unwrap();
    assert!(exp_rep.passed, "missed exploratory class must never alter binding verdict");
    assert_eq!(exp_rep.binding_classes_total, 12);
    assert_eq!(exp_rep.exploratory_macro_average_ppm, Some(0));
}

#[test]
fn v10_fault_library_and_pr3_consumer_registrations_and_bdf061_attribution() {
    let pins = sample_pins();
    let mut all_entries = d11_gate_rb04_entries(pins);
    all_entries.extend(required_input_direct_control_entries(pins));
    all_entries.extend(pr3_consumer_extension_entries(digest_label("fixture:consumers-v1")));
    let full_lib = MutationLibrary::build(
        "m0-master-fault-library-v1",
        digest_label("candidate:m0-cut-01"),
        digest_label("registry:m0-v1"),
        all_entries,
    )
    .expect("build master BD-043 library");

    // Verify all 12 D-11 binding denominator classes are strictly separated from consumer extensions.
    let rb04_denom_count = full_lib
        .entries()
        .filter(|e| e.in_gate_rb04_denominator)
        .count();
    assert_eq!(rb04_denom_count, 12);

    // Verify required PR3 consumer classes + controls exist & Survey refusals 246/247 pinned.
    assert_eq!(full_lib.get("survey.truncated_raw_object").unwrap().expected_refusal_code, Some(246));
    assert_eq!(full_lib.get("survey.changed_parser_version").unwrap().expected_refusal_code, Some(247));
    assert!(full_lib.has_class("torn_tail"));
    assert_eq!(full_lib.controls("torn_tail")[0].as_str(), "f2a_quarantine");
    assert!(full_lib.has_class("corrupt_range_b"));
    assert_eq!(full_lib.controls("corrupt_range_b")[0].as_str(), "publication_stop");
    assert!(full_lib.has_class("crash_post_commit_pre_ack"));
    assert_eq!(full_lib.controls("crash_post_commit_pre_ack")[0].as_str(), "key_replay");
    assert!(full_lib.has_class("flag_true"));
    assert!(full_lib.has_class("rb04.f2.fuel_misstatement_risk17"));
    assert!(full_lib.has_class("alloc.codec_corruption"));
    assert!(full_lib.has_class("close.ppa_injection"));

    // V-10 validation: accept valid catch & "missed"; reject unknown class/control/trial/digest.
    let d = full_lib.library_digest();
    assert!(full_lib.validate_v10_fault_record(d, "torn_tail", d, 0, "f2a_quarantine").is_ok());
    assert!(full_lib.validate_v10_fault_record(d, "torn_tail", d, 0, "missed").is_ok());
    assert!(matches!(
        full_lib.validate_v10_fault_record(d, "unregistered.class", d, 0, "missed"),
        Err(MutationError::UnknownClass(_))
    ));
    assert!(matches!(
        full_lib.validate_v10_fault_record(d, "torn_tail", d, 0, "wrong_control"),
        Err(MutationError::UnregisteredControl { .. })
    ));
    assert!(matches!(
        full_lib.validate_v10_fault_record(d, "torn_tail", d, 1, "f2a_quarantine"),
        Err(MutationError::TrialIndexOutOfRange { .. })
    ));
    assert!(matches!(
        full_lib.validate_v10_fault_record(d, "torn_tail", digest_label("stale"), 0, "f2a_quarantine"),
        Err(MutationError::LibraryDigestMismatch { .. })
    ));

    // Exported V-10 JSON manifest is valid JSON containing library_digest and all classes.
    let v10 = full_lib.to_v10_json();
    assert!(v10.contains(&full_lib.digest_prefixed()));
    assert!(v10.contains("\"f2a_quarantine\""));

    // Historical B7 F20 aggregate-only failed diagnostic (~68%, 3/8 deterministic classes missed).
    let diag = AggregateOnlyDiagnostic::from_counts(
        8,
        vec![
            "rb04.det.base_year_2018".to_owned(),
            "rb04.det.latest_vintage_for_first_2024".to_owned(),
            "rb04.det.2019_current_for_2020_prior".to_owned(),
        ],
        808,
        550, // ~68.07%
        true,
    );
    assert!(!diag.passed);
    assert_eq!(diag.deterministic_caught, 5);
    assert_eq!(diag.deterministic_missed_classes.len(), 3);
    assert!((670_000..=690_000).contains(&diag.detection_rate_ppm));

    // BDF-061 qualified C2/C3 attribution join.
    let good_proof = IndependentLocatorProof {
        concept_id: "ferc:TotalCostOfService".to_owned(),
        locator: "Page700:L9:col_c".to_owned(),
        expected_vintage: 2,
        expected_value_mantissa: 12_500_000,
        expected_unit_code: "USD".to_owned(),
        proof_digest: digest_label("bd285:proof-01"),
    };
    assert!(
        evaluate_c2_c3_attribution(&ConceptAttributionInput {
            concept_id: "ferc:TotalCostOfService".to_owned(),
            filing_vintage: 2,
            value_mantissa: 12_500_000,
            unit_code: "USD".to_owned(),
            locator_proof: Some(good_proof.clone()),
        })
        .is_qualified()
    );
    assert!(matches!(
        evaluate_c2_c3_attribution(&ConceptAttributionInput {
            concept_id: "ferc:TotalCostOfService".to_owned(),
            filing_vintage: 2,
            value_mantissa: 12_500_000,
            unit_code: "USD".to_owned(),
            locator_proof: None,
        }),
        AttributionDisposition::WithheldMissingProof { .. }
    ));
    assert!(matches!(
        evaluate_c2_c3_attribution(&ConceptAttributionInput {
            concept_id: "ferc:TotalCostOfService".to_owned(),
            filing_vintage: 3, // wrong vintage!
            value_mantissa: 12_500_000,
            unit_code: "USD".to_owned(),
            locator_proof: Some(good_proof.clone()),
        }),
        AttributionDisposition::WithheldWrongVintage { expected: 2, observed: 3, .. }
    ));
    assert!(matches!(
        evaluate_c2_c3_attribution(&ConceptAttributionInput {
            concept_id: "ferc:TotalCostOfService".to_owned(),
            filing_vintage: 2,
            value_mantissa: 99_999_999,
            unit_code: "USD".to_owned(),
            locator_proof: Some(IndependentLocatorProof {
                proof_digest: Digest::from_bytes([1u8; 32]),
                ..good_proof
            }),
        }),
        AttributionDisposition::WithheldValueOrUnitMismatch { .. }
    ));
}
