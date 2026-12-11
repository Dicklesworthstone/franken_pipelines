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
