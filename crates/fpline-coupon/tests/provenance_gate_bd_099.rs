//! BD-099: Unit, property, negative, direct-control matrix, and BDF-055 cut-binding tests
//! for `fpline_coupon::provenance_gate` (`GATE-DATA-02`).

use std::collections::BTreeSet;

use fpline_core::hash::hash;
use fpline_coupon::provenance_gate::{
    CutFactEntry, DirectControlTrial, DirectFaultClass, FactOrigin, GATE_DATA_02_ID,
    ProvenanceFamily, ProvenanceGateError, ProvenanceGateInput, RawObjectManifestEntry,
    ReparsedFactKey, evaluate_gate_data_02,
};

fn full_trials(lib_digest: fpline_core::Digest) -> Vec<DirectControlTrial> {
    let mut out = Vec::new();
    for cls in DirectFaultClass::REQUIRED_MATRIX_CLASSES {
        for fam in ProvenanceFamily::REQUIRED_DIRECT_CONTROL_FAMILIES {
            let ctl = format!("direct:{cls:?}:{fam:?}");
            out.push(DirectControlTrial {
                gate_id: GATE_DATA_02_ID.into(),
                class: cls,
                family: fam,
                library_digest: lib_digest,
                trial_id: format!("tr-{cls:?}-{fam:?}"),
                expected_direct_control: ctl.clone(),
                caught_by_control: Some(ctl),
            });
        }
    }
    for cls in DirectFaultClass::PROVENANCE_ONLY_CLASSES {
        let ctl = format!("direct:{cls:?}");
        out.push(DirectControlTrial {
            gate_id: GATE_DATA_02_ID.into(),
            class: cls,
            family: ProvenanceFamily::Form6,
            library_digest: lib_digest,
            trial_id: format!("tr-{cls:?}"),
            expected_direct_control: ctl.clone(),
            caught_by_control: Some(ctl),
        });
    }
    out
}

fn baseline_input() -> ProvenanceGateInput {
    let lib = hash(b"bd043:fault-lib:v1");
    let raw1_sha = hash(b"raw-form6-2025-sha256");
    let raw1_cas = hash(b"raw-form6-2025-cas");
    let raw2_sha = hash(b"raw-appendix-pdf-sha256");
    let raw2_cas = hash(b"raw-appendix-pdf-cas");
    let f1_dig = hash(b"fact:ff_001:canonical");
    let f2_dig = hash(b"fact:ff_xwalk_001:derived");
    let f3_dig = hash(b"fact:oracle_appendix_01:transcribed");

    ProvenanceGateInput {
        anchor_id: "anc_0000000000000001".into(),
        candidate_digest: hash(b"cand:m0:v1"),
        filing_cut_digest: hash(b"cut:cell-fil:v1"),
        ingest_manifest_digest: hash(b"manifest:ingest:v1"),
        parser_registry_digest: hash(b"parsers:v1"),
        fault_library_digest: lib,
        testlog_cas_digest: hash(b"testlog:bd099:v1"),
        registered_parsers: BTreeSet::from([("xbrl_form6".into(), "1.0.0".into())]),
        raw_objects: vec![
            RawObjectManifestEntry {
                raw_sha256: raw1_sha,
                cas_blake3: raw1_cas,
                byte_len: 1024,
                harvest_receipt_digest: hash(b"rcpt:1"),
                parser_id: "xbrl_form6".into(),
                parser_version: "1.0.0".into(),
                schema_quarantined: false,
            },
            RawObjectManifestEntry {
                raw_sha256: raw2_sha,
                cas_blake3: raw2_cas,
                byte_len: 4096,
                harvest_receipt_digest: hash(b"rcpt:2"),
                parser_id: "pdf_capture".into(),
                parser_version: "1.0.0".into(),
                schema_quarantined: false,
            },
        ],
        cut_facts: vec![
            CutFactEntry {
                fact_id: "ff_001".into(),
                family: ProvenanceFamily::Form6,
                subject_id: "C000123".into(),
                vintage_id: "orig-2026-04".into(),
                raw_sha256: raw1_sha,
                cas_blake3: raw1_cas,
                parser_id: "xbrl_form6".into(),
                parser_version: "1.0.0".into(),
                locator: "xbrl:p700:L9".into(),
                locator_end_offset: 512,
                canonical_fact_digest: f1_dig,
                origin: FactOrigin::ParsedFromRaw,
                transitive_grants_valid: true,
            },
            CutFactEntry {
                fact_id: "ff_xwalk_001".into(),
                family: ProvenanceFamily::Crosswalk,
                subject_id: "C000123".into(),
                vintage_id: "orig-2026-04".into(),
                raw_sha256: raw1_sha,
                cas_blake3: raw1_cas,
                parser_id: "xwalk_m0".into(),
                parser_version: "1.0.0".into(),
                locator: "xwalk:link:1".into(),
                locator_end_offset: 0,
                canonical_fact_digest: f2_dig,
                origin: FactOrigin::DerivedFromCut {
                    evidence_refs: vec!["ff_001".into()],
                    rederived_digest: f2_dig,
                },
                transitive_grants_valid: true,
            },
            CutFactEntry {
                fact_id: "oracle_app_01".into(),
                family: ProvenanceFamily::OracleAppendix,
                subject_id: "C000010".into(),
                vintage_id: "2016-01-21".into(),
                raw_sha256: raw2_sha,
                cas_blake3: raw2_cas,
                parser_id: "pdf_capture".into(),
                parser_version: "1.0.0".into(),
                locator: "Appendix A p.1 row 1".into(),
                locator_end_offset: 2048,
                canonical_fact_digest: f3_dig,
                origin: FactOrigin::TranscribedOracle {
                    capture_record_digest: hash(b"capture:bd064:01"),
                },
                transitive_grants_valid: true,
            },
        ],
        reparsed_facts: vec![ReparsedFactKey {
            fact_id: "ff_001".into(),
            raw_sha256: raw1_sha,
            parser_id: "xbrl_form6".into(),
            parser_version: "1.0.0".into(),
            locator: "xbrl:p700:L9".into(),
            canonical_fact_digest: f1_dig,
        }],
        direct_control_trials: full_trials(lib),
    }
}

#[test]
fn complete_provenance_separate_denominators_order_invariance_and_bdf055_handoff() {
    let inp_a = baseline_input();
    let rep_a = evaluate_gate_data_02(&inp_a).unwrap();
    assert!(rep_a.passed);
    assert_eq!(rep_a.total_facts, 3);
    assert_eq!(rep_a.raw_object_count, 2);
    // Transcribed oracle stays in its own denominator, never inflating reparsed_denominator!
    assert_eq!(rep_a.reparsed_denominator, 1);
    assert_eq!(rep_a.reparsed_matched, 1);
    assert_eq!(rep_a.derived_denominator, 1);
    assert_eq!(rep_a.derived_matched, 1);
    assert_eq!(rep_a.transcribed_denominator, 1);
    assert_eq!(rep_a.transcribed_verified, 1);
    assert!(rep_a.mismatches.is_empty());

    // BDF-055 handoff verifies exact cut and rejects sibling-cut substitution.
    assert!(rep_a.handoff.verify_for_cut(&inp_a.anchor_id, inp_a.candidate_digest, inp_a.filing_cut_digest).is_ok());
    assert!(matches!(
        rep_a.handoff.verify_for_cut(&inp_a.anchor_id, hash(b"sibling-candidate"), inp_a.filing_cut_digest),
        Err(ProvenanceGateError::CutSubstitutionMismatch(_))
    ));

    // Order-invariance: reversing raw_objects, cut_facts, and trials yields bit-identical digests.
    let mut inp_b = baseline_input();
    inp_b.raw_objects.reverse();
    inp_b.cut_facts.reverse();
    inp_b.direct_control_trials.reverse();
    let rep_b = evaluate_gate_data_02(&inp_b).unwrap();
    assert_eq!(rep_a.report_digest, rep_b.report_digest);
    assert_eq!(rep_a.handoff.handoff_digest, rep_b.handoff.handoff_digest);
}

#[test]
fn refusals_246_247_242_344_downstream_catch_miss_and_cross_gate_rejection() {
    // 1. locator_out_of_bounds -> 246 NoProvenanceChain.
    let mut oob = baseline_input();
    oob.cut_facts[0].locator_end_offset = 9999;
    let r_oob = evaluate_gate_data_02(&oob).unwrap();
    assert!(!r_oob.passed);
    assert!(r_oob.mismatches.iter().any(|m| m.refusal_code == 246));

    // 2. equal_value_different_provenance (altered raw_sha256 in reparse with stable canonical digest) -> 247.
    let mut diff_prov = baseline_input();
    diff_prov.reparsed_facts[0].raw_sha256 = hash(b"altered-raw-bytes");
    let r_dp = evaluate_gate_data_02(&diff_prov).unwrap();
    assert!(!r_dp.passed);
    assert!(r_dp.mismatches.iter().any(|m| m.refusal_code == 247));

    // 3. Silent drop (extra reparsed fact absent from cut) -> 247.
    let mut drop_inp = baseline_input();
    let mut extra = drop_inp.reparsed_facts[0].clone();
    extra.fact_id = "ff_dropped".into();
    drop_inp.reparsed_facts.push(extra);
    let r_drop = evaluate_gate_data_02(&drop_inp).unwrap();
    assert!(!r_drop.passed);
    assert!(r_drop.mismatches.iter().any(|m| m.fact_id == "ff_dropped" && m.refusal_code == 247));

    // 4. parser_version_bump_quarantines -> 242 SchemaDrift.
    let mut quar = baseline_input();
    quar.raw_objects[0].schema_quarantined = true;
    let r_q = evaluate_gate_data_02(&quar).unwrap();
    assert!(!r_q.passed);
    assert!(r_q.mismatches.iter().any(|m| m.refusal_code == 242));

    // 5. Transitive grant exceeded -> 344.
    let mut grant = baseline_input();
    grant.cut_facts[0].transitive_grants_valid = false;
    let r_g = evaluate_gate_data_02(&grant).unwrap();
    assert!(!r_g.passed);
    assert!(r_g.mismatches.iter().any(|m| m.refusal_code == 344));

    // 6. Catching only at a downstream aggregate check counts as MISSED for direct control!
    let mut ds_catch = baseline_input();
    ds_catch.direct_control_trials[0].caught_by_control = Some("downstream:aggregate_only".into());
    let r_ds = evaluate_gate_data_02(&ds_catch).unwrap();
    assert!(!r_ds.passed);

    // 7. Citing BD-082 GATE-RB-04 trial evidence inside GATE-DATA-02 is structurally refused!
    let mut cross = baseline_input();
    cross.direct_control_trials[0].gate_id = "GATE-RB-04".into();
    assert!(matches!(
        evaluate_gate_data_02(&cross),
        Err(ProvenanceGateError::CrossGateEvidenceRejected(_))
    ));
}

#[test]
fn derived_rows_need_every_leaf_even_across_cycles_or_denials() {
    let mut cut = baseline_input();
    let mut second = cut.cut_facts[1].clone();
    second.fact_id = "ff_derived_again".into();
    second.origin = FactOrigin::DerivedFromCut {
        evidence_refs: vec!["ff_xwalk_001".into(), "oracle_app_01".into()],
        rederived_digest: second.canonical_fact_digest,
    };
    cut.cut_facts.push(second);
    let good = evaluate_gate_data_02(&cut).unwrap();
    assert!(good.passed);
    assert_eq!(good.derived_matched, 2);
    cut.cut_facts.reverse();
    assert_eq!(evaluate_gate_data_02(&cut).unwrap(), good);

    let mut cycle = cut.clone();
    if let FactOrigin::DerivedFromCut { evidence_refs, .. } = &mut cycle.cut_facts[2].origin {
        evidence_refs.push("ff_derived_again".into());
    }
    let report = evaluate_gate_data_02(&cycle).unwrap();
    assert!(!report.passed);
    assert_eq!((report.derived_matched, report.derived_denominator), (0, 2));
    assert_eq!(report.mismatches.iter().filter(|m| m.reason == "derived_unrooted_evidence").count(), 2);
    assert!(report.handoff.verify_for_cut(&cut.anchor_id, cut.candidate_digest, cut.filing_cut_digest).is_err());

    for i in 0..cut.cut_facts.len() {
        let mut denied = cut.clone();
        denied.cut_facts[i].transitive_grants_valid = false;
        let report = evaluate_gate_data_02(&denied).unwrap();
        assert!(!report.passed);
        assert_eq!((report.reparsed_denominator, report.derived_denominator, report.transcribed_denominator), (1, 2, 1));
        assert_eq!(report.derived_matched, u64::from(i <= 1));
        assert!(report.mismatches.iter().any(|m| m.refusal_code == 344));
    }
    cut.reparsed_facts.clear();
    let missing = evaluate_gate_data_02(&cut).unwrap();
    assert_eq!((missing.reparsed_matched, missing.derived_matched), (0, 0));
}

#[test]
fn raw_census_cannot_silently_omit_an_object_or_override_its_parser() {
    let mut cut = baseline_input();
    let good = evaluate_gate_data_02(&cut).unwrap();
    let mut raw = cut.raw_objects[0].clone();
    cut.raw_objects.push(raw.clone());
    assert_eq!(evaluate_gate_data_02(&cut).unwrap(), good);
    cut.raw_objects[2].schema_quarantined = true;
    assert!(evaluate_gate_data_02(&cut).is_err());
    cut.raw_objects.reverse();
    assert!(evaluate_gate_data_02(&cut).is_err());

    raw.raw_sha256 = hash(b"another-object");
    raw.cas_blake3 = hash(b"another-root");
    cut.raw_objects[0] = raw;
    let report = evaluate_gate_data_02(&cut).unwrap();
    assert_eq!(report.raw_object_count, 3);
    assert!(!report.passed);
    assert!(report.mismatches.iter().any(|m| m.reason == "raw_object_without_source_fact"));

    for i in [0, 2] {
        let mut cut = baseline_input();
        cut.cut_facts[i].locator_end_offset = 0;
        assert!(!evaluate_gate_data_02(&cut).unwrap().passed);
    }
}

#[test]
fn receipts_commit_to_inventory_and_trial_results_even_when_counts_match() {
    let cut = baseline_input();
    let good = evaluate_gate_data_02(&cut).unwrap();
    good.handoff.verify_for_input(&cut).unwrap();
    for change in 0..7 {
        let mut other = cut.clone();
        let replacement = hash(b"substitution");
        match change {
            0 => {
                other.raw_objects[0].raw_sha256 = replacement;
                other.cut_facts[0].raw_sha256 = replacement;
                other.reparsed_facts[0].raw_sha256 = replacement;
            }
            1 => {
                other.cut_facts[0].canonical_fact_digest = replacement;
                other.reparsed_facts[0].canonical_fact_digest = replacement;
            }
            2 => other.raw_objects[0].harvest_receipt_digest = replacement,
            3 => other.direct_control_trials[0].trial_id.push_str("-retry"),
            4 => other.cut_facts[2].origin = FactOrigin::TranscribedOracle { capture_record_digest: replacement },
            5 => other.cut_facts[0].family = ProvenanceFamily::Form2,
            _ => other.ingest_manifest_digest = replacement,
        }
        let report = evaluate_gate_data_02(&other).unwrap();
        assert!(report.passed);
        assert_ne!(report.report_digest, good.report_digest);
        assert_ne!(report.handoff.handoff_digest, good.handoff.handoff_digest);
        assert!(good.handoff.verify_for_input(&other).is_err());
    }
    let mut tampered = good.handoff;
    tampered.testlog_cas_digest = hash(b"other log");
    assert!(tampered.verify_for_cut(&cut.anchor_id, cut.candidate_digest, cut.filing_cut_digest).is_err());
}

#[test]
fn trials_have_unique_ids_named_controls_and_individual_failure_evidence() {
    let mut cut = baseline_input();
    cut.direct_control_trials.push(cut.direct_control_trials[0].clone());
    assert!(evaluate_gate_data_02(&cut).is_err());
    let mut cut = baseline_input();
    cut.direct_control_trials[0].expected_direct_control.clear();
    cut.direct_control_trials[0].caught_by_control = Some(String::new());
    assert!(evaluate_gate_data_02(&cut).is_err());
    let mut failures = BTreeSet::new();
    let base = baseline_input();
    for i in 0..base.direct_control_trials.len() {
        let mut cut = base.clone();
        cut.direct_control_trials[i].caught_by_control = None;
        let report = evaluate_gate_data_02(&cut).unwrap();
        assert!(!report.passed);
        assert!(failures.insert(report.report_digest));
    }
    assert_eq!(failures.len(), 22);
}

#[test]
fn bd043_registered_census_is_source_bound_and_credits_only_the_designated_control() {
    use fpline_coupon::mutation::{TrialOutcome, derive_trial_seed};
    use fpline_coupon::provenance_gate::controls::{SurveyControls, SurveyFixtures};
    use fpline_object::CasStore;

    // Exercise attribution on controlled observations. This is a test of the
    // registration boundary, not a claim about any production parser's catches.
    let dir = std::env::temp_dir().join(format!("bd099-controls-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let mut cas = CasStore::open(&dir).unwrap();
    let mut cut = baseline_input();
    cut.direct_control_trials.clear();
    let mut fixtures = SurveyFixtures::new();
    fixtures.insert(ProvenanceFamily::Form6, cut.raw_objects[0].raw_sha256);
    for family in [ProvenanceFamily::Form2, ProvenanceFamily::Tariff, ProvenanceFamily::BlsPpiFg] {
        let mut raw = cut.raw_objects[0].clone();
        let mut fact = cut.cut_facts[0].clone();
        let mut reparsed = cut.reparsed_facts[0].clone();
        raw.raw_sha256 = hash(format!("source-{family:?}").as_bytes());
        raw.cas_blake3 = hash(format!("root-{family:?}").as_bytes());
        raw.harvest_receipt_digest = hash(format!("receipt-{family:?}").as_bytes());
        fact.raw_sha256 = raw.raw_sha256;
        fact.cas_blake3 = raw.cas_blake3;
        fact.family = family;
        fact.fact_id = format!("ff_{family:?}");
        reparsed.raw_sha256 = raw.raw_sha256;
        reparsed.fact_id = fact.fact_id.clone();
        fixtures.insert(family, raw.raw_sha256);
        cut.raw_objects.push(raw);
        cut.cut_facts.push(fact);
        cut.reparsed_facts.push(reparsed);
    }
    let controls = SurveyControls::register(&mut cas, &cut, hash(b"registry"), &fixtures).unwrap();
    let registered = controls.registration();
    assert_eq!(registered.entry_count, 22);
    assert_eq!(cas.get_verified(registered.cas_root).unwrap().1, registered.library.canonical_bytes());
    cut.fault_library_digest = registered.library_digest;
    let mut trials: Vec<_> = registered.library.entries().map(|e| {
        assert_eq!(e.owner_bead, "BD-099");
        assert!(!e.in_gate_rb04_denominator);
        TrialOutcome {
            class_id: e.class_id.clone(), trial_idx: 0,
            seed: derive_trial_seed(registered.library_digest, &e.class_id, 0),
            original_digest: e.fixture_digest,
            mutated_digest: hash(e.class_id.as_bytes()), applicable: true,
            affected_filers: vec!["fixture".into()], affected_fields: vec![e.class_id.clone()],
            before_value: "original".into(), after_value: "changed".into(),
            control_outcomes: [(e.controls[0].as_str().to_owned(), true)].into_iter().collect(),
            headline_unchanged: true, output_summary: "control attribution fixture".into(),
        }
    }).collect();
    let (good, audit) = controls.evaluate(cut.clone(), trials.clone()).unwrap();
    assert!(good.passed && audit.passed);
    assert_eq!(audit.binding_detected_total, 22);
    trials.reverse();
    assert_eq!(controls.evaluate(cut.clone(), trials.clone()).unwrap().0, good);
    let mut miss = trials.clone();
    miss[0].control_outcomes = [("downstream".to_owned(), true)].into_iter().collect();
    let (gate, audit) = controls.evaluate(cut.clone(), miss).unwrap();
    assert!(!gate.passed && !audit.passed);
    assert_eq!(audit.binding_missed_total, 1);
    assert!(!controls.evaluate(cut.clone(), trials[1..].to_vec()).unwrap().0.passed);
    for change in 0..5 {
        let mut other = trials.clone();
        match change {
            0 => other[0].seed ^= 1,
            1 => other[0].original_digest = hash(b"sibling"),
            2 => other[0].mutated_digest = other[0].original_digest,
            3 => other[0].class_id = "rb04.f2.identity_swap".into(),
            _ => other.push(other[0].clone()),
        }
        assert!(controls.evaluate(cut.clone(), other).is_err());
    }
    let mut sibling = cut.clone();
    sibling.candidate_digest = hash(b"sibling");
    assert!(controls.evaluate(sibling, trials.clone()).is_err());
    let mut sibling = cut.clone();
    sibling.ingest_manifest_digest = hash(b"sibling manifest");
    let other = SurveyControls::register(&mut cas, &sibling, hash(b"registry"), &fixtures).unwrap();
    assert_ne!(registered.library_digest, other.registration().library_digest);
    assert!(controls.evaluate(sibling, trials.clone()).is_err());
    cut.cut_facts.retain(|f| f.family != ProvenanceFamily::Tariff);
    assert!(controls.evaluate(cut, trials).is_err());
}
