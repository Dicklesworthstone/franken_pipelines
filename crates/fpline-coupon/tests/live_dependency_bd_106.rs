//! BD-106 (`GATE-COUP-02/M0/live-dependency`): Claim-scoped live-dependency proof harness,
//! `P-20` three-digest separation (`raw_fixture_digest` vs `full_world_root` vs `croot`),
//! planted hard-coded literal and over-broad leak controls, sibling receipt rejection,
//! and (under `m0-ratebase`) real `fpline-regscreen::keystone` live-dependency edges!

use fpline_core::hash::hash;
use fpline_coupon::live_dependency::{
    ArtifactDependencyManifest, CandidateSnapshot, ClaimScopedRootInput, EdgeRole, EdgeVerdict,
    ExpectedPerturbationEffect, GATE_COUP_02_STAGE, LiveDependencyEvaluator, RegisteredEdge,
    compute_croot,
};

fn base_croot(val: &str, cohort: [u8; 32], evidence: Vec<(String, String)>) -> [u8; 32] {
    compute_croot(&ClaimScopedRootInput {
        claim_id: "KA-RB-01/nopr".into(),
        value_fmt_qty: val.into(),
        unit: "pp".into(),
        disposition_or_refusal: "PASS".into(),
        recipe_id_version: "kahn@1".into(),
        selection_rule_id_version: "type7-10-90@1".into(),
        cohort_membership_digest: cohort,
        tolerance_id: "KA-RB-01".into(),
        ordered_value_bearing_evidence: evidence,
    })
}

#[test]
fn planted_hardcoded_literal_overbroad_leak_and_sibling_substitution_are_caught() {
    let manifest = ArtifactDependencyManifest {
        artifact_id: "KA-RB-01/nopr".into(),
        recipe_id_version: "kahn@1".into(),
        selection_rule_id_version: "type7-10-90@1".into(),
        tolerance_id: "KA-RB-01".into(),
        edges: vec![
            RegisteredEdge {
                edge_id: "e.cos_end".into(),
                role: EdgeRole::ValueBearing,
                expected: ExpectedPerturbationEffect::ValueAndCrootMove,
                description: "Perturbing retained filer COS_end moves value and croot".into(),
            },
            RegisteredEdge {
                edge_id: "e.taps_excluded".into(),
                role: EdgeRole::Selection,
                expected: ExpectedPerturbationEffect::UnaffectedExcludedRow,
                description: "Perturbing excluded TAPS row leaves value, cohort, and croot unchanged".into(),
            },
            RegisteredEdge {
                edge_id: "e.locator_provenance".into(),
                role: EdgeRole::Provenance,
                expected: ExpectedPerturbationEffect::ProvenanceOnlyUnchanged,
                description: "Changing source locator moves raw+provenance digests only".into(),
            },
            RegisteredEdge {
                edge_id: "e.missing_row_refusal".into(),
                role: EdgeRole::Selection,
                expected: ExpectedPerturbationEffect::RefusesCode(270),
                description: "Withholding required row refuses FPLINE-REF-270".into(),
            },
        ],
    };

    let cohort0 = *hash(b"cohort-196").as_bytes();
    let croot0 = base_croot("-1.423294048624", cohort0, vec![("C001:end_cost".into(), "1000".into())]);
    let base = CandidateSnapshot {
        artifact_id: "KA-RB-01/nopr".into(),
        cut_anchor: "anc_0001".into(),
        raw_fixture_digest: *hash(b"raw-base").as_bytes(),
        full_world_root: *hash(b"world-base").as_bytes(),
        croot: croot0,
        cohort_membership_digest: cohort0,
        provenance_digest: *hash(b"prov-base").as_bytes(),
        diagnostic_digest: *hash(b"diag-base").as_bytes(),
        value_repr: "-1.423294048624".into(),
        refusal_code: None,
    };

    // 1. Truthful candidate satisfies all 4 registered edges -> stage PASS.
    let mut good = LiveDependencyEvaluator::new("commit-1", "anc_0001").unwrap();
    good.register_manifest(manifest.clone()).unwrap();

    let pert_val = CandidateSnapshot {
        raw_fixture_digest: *hash(b"raw-pert-cos").as_bytes(),
        full_world_root: *hash(b"world-pert-cos").as_bytes(),
        croot: base_croot("-1.400000000000", cohort0, vec![("C001:end_cost".into(), "1500".into())]),
        value_repr: "-1.400000000000".into(),
        ..base.clone()
    };
    assert!(good.evaluate_edge("KA-RB-01/nopr", "e.cos_end", &base, &pert_val).unwrap().verdict.is_covered());

    let pert_taps = CandidateSnapshot {
        raw_fixture_digest: *hash(b"raw-pert-taps").as_bytes(),
        full_world_root: *hash(b"world-pert-taps").as_bytes(),
        // Value, cohort, and croot remain strictly bit-identical!
        ..base.clone()
    };
    assert!(good.evaluate_edge("KA-RB-01/nopr", "e.taps_excluded", &base, &pert_taps).unwrap().verdict.is_covered());

    let pert_prov = CandidateSnapshot {
        raw_fixture_digest: *hash(b"raw-pert-prov").as_bytes(),
        full_world_root: *hash(b"world-pert-prov").as_bytes(),
        provenance_digest: *hash(b"prov-alt-locator").as_bytes(),
        ..base.clone()
    };
    assert!(good.evaluate_edge("KA-RB-01/nopr", "e.locator_provenance", &base, &pert_prov).unwrap().verdict.is_covered());

    let pert_refuse = CandidateSnapshot {
        raw_fixture_digest: *hash(b"raw-withheld").as_bytes(),
        refusal_code: Some(270),
        ..base.clone()
    };
    assert!(good.evaluate_edge("KA-RB-01/nopr", "e.missing_row_refusal", &base, &pert_refuse).unwrap().verdict.is_covered());

    let rec = good.finalize().unwrap();
    assert!(rec.passed, "{rec:?}");
    assert_eq!(rec.stage_key, GATE_COUP_02_STAGE);
    assert_eq!(rec.covered_edges, 4);
    assert_eq!(rec.total_edges, 4);
    let child = rec.to_gate_child_receipt();
    assert!(child.passed);
    assert_eq!(child.gate_id, GATE_COUP_02_STAGE);

    // 2. Planted hard-coded literal candidate: value & croot fail to move -> MissedDependency -> stage FAIL!
    let mut bad_literal = LiveDependencyEvaluator::new("commit-1", "anc_0001").unwrap();
    bad_literal.register_manifest(manifest.clone()).unwrap();
    let hardcoded = CandidateSnapshot {
        raw_fixture_digest: *hash(b"raw-pert-cos").as_bytes(),
        ..base.clone()
    };
    let r_lit = bad_literal.evaluate_edge("KA-RB-01/nopr", "e.cos_end", &base, &hardcoded).unwrap();
    assert!(matches!(r_lit.verdict, EdgeVerdict::MissedDependency(_)));
    let rec_lit = bad_literal.finalize().unwrap();
    assert!(!rec_lit.passed);
    assert!(rec_lit.artifacts["KA-RB-01/nopr"].missed_edges >= 1);

    // 3. Planted over-broad candidate: excluded TAPS row leaks into value/croot -> UnexpectedLeak -> stage FAIL!
    let mut bad_leak = LiveDependencyEvaluator::new("commit-1", "anc_0001").unwrap();
    bad_leak.register_manifest(manifest.clone()).unwrap();
    let leaky = CandidateSnapshot {
        raw_fixture_digest: *hash(b"raw-pert-taps").as_bytes(),
        croot: base_croot("-1.500000000000", cohort0, vec![("TAPS".into(), "999".into())]),
        value_repr: "-1.500000000000".into(),
        ..base.clone()
    };
    let r_leak = bad_leak.evaluate_edge("KA-RB-01/nopr", "e.taps_excluded", &base, &leaky).unwrap();
    assert!(matches!(r_leak.verdict, EdgeVerdict::UnexpectedLeak(_)));
    let rec_leak = bad_leak.finalize().unwrap();
    assert!(!rec_leak.passed);
    assert_eq!(rec_leak.artifacts["KA-RB-01/nopr"].unexpected_leaks, 1);

    // 4. Sibling artifact / wrong-cut receipt substitution is explicitly rejected!
    let mut bad_sib = LiveDependencyEvaluator::new("commit-1", "anc_0001").unwrap();
    bad_sib.register_manifest(manifest.clone()).unwrap();
    let sibling = CandidateSnapshot {
        artifact_id: "KA-RB-01/final".into(),
        ..pert_val
    };
    let r_sib = bad_sib.evaluate_edge("KA-RB-01/nopr", "e.cos_end", &base, &sibling).unwrap();
    assert_eq!(r_sib.verdict, EdgeVerdict::SiblingOrWrongCutRejected);
    assert!(!bad_sib.finalize().unwrap().passed);

    // Pass 9A: post-trial manifest registration is refused mechanically (BD-106 pre-registration law),
    // and a no-op RefusesCode perturbation (unchanged raw_fixture_digest) is caught as MissedDependency!
    let mut second_m = manifest.clone();
    second_m.artifact_id = "KA-RB-02/movement".into();
    assert!(bad_sib.register_manifest(second_m).is_err());

    let mut noop_ref = LiveDependencyEvaluator::new("commit-1", "anc_0001").unwrap();
    noop_ref.register_manifest(manifest).unwrap();
    let same_raw_ref = CandidateSnapshot {
        refusal_code: Some(270),
        ..base.clone()
    };
    let r_noop = noop_ref
        .evaluate_edge("KA-RB-01/nopr", "e.missing_row_refusal", &base, &same_raw_ref)
        .unwrap();
    assert!(matches!(r_noop.verdict, EdgeVerdict::MissedDependency(_)));
}

#[cfg(feature = "m0-ratebase")]
#[test]
fn real_keystone_ka_rb_03_live_dependency_proof() {
    use fpline_regscreen::keystone::{
        BorderDirection, CerFlow, FlowUnit, HASKETT, Product, compare_volumes,
    };
    use fpline_regscreen::multiplier::{SourcePin, SourcePinSpec};
    use fpline_time::{AvailabilityTime, Instant, Month, SupportedTime};
    use fpline_units::{Rational, RuntimeId, WorldId};

    let at = Instant::from_unix_seconds(1_735_689_600);
    let mk_pin = |locator: &str| {
        SourcePin::from_supplied(SourcePinSpec {
            world: WorldId::parse("shp.keystone").unwrap(),
            receipt: RuntimeId::parse("rcpt_ld_ks").unwrap(),
            receipt_digest: hash(locator.as_bytes()),
            source_sha256: [0x33; 32],
            locator: locator.into(),
            vintage: "v1".into(),
            publication_time: SupportedTime::at(at),
            available_to_decider: AvailabilityTime::at(at),
            sequence: 1,
        })
        .unwrap()
    };
    let mk_rows = |pin: &SourcePin, heavy_jan: &str| {
        let mut rows = Vec::new();
        for month in 1u8..=12 {
            for product in [Product::Heavy, Product::Light] {
                rows.push(CerFlow {
                    source: pin.fingerprint(),
                    record: rows.len() as u64 + 1,
                    period: Month::new(2024, month).unwrap(),
                    product,
                    company: "Synthetic Keystone".into(),
                    point: HASKETT.into(),
                    trade_type: "Export".into(),
                    direction: BorderDirection::IntoUnitedStates,
                    unit: FlowUnit::ThousandCubicMetresPerDay,
                    daily_token: if product == Product::Heavy && month == 1 {
                        heavy_jan.into()
                    } else if product == Product::Heavy {
                        "80.0".into()
                    } else {
                        "10.0".into()
                    },
                });
            }
        }
        rows
    };

    let snap = |raw_tag: &[u8], pin: &SourcePin, rows: &[CerFlow], filed: i128| -> CandidateSnapshot {
        let cohort = *hash(format!("2024:{}", rows.len()).as_bytes()).as_bytes();
        match compare_volumes(2024, "Synthetic Keystone", pin, rows, Rational::from_integer(filed)) {
            Ok(vol) => {
                let val_str = format!("{}/{}", vol.cer_barrels.numerator(), vol.cer_barrels.denominator());
                let croot = compute_croot(&ClaimScopedRootInput {
                    claim_id: "KA-RB-03".into(),
                    value_fmt_qty: val_str.clone(),
                    unit: "bbl".into(),
                    disposition_or_refusal: format!("within_1pct={}", vol.within_one_percent),
                    recipe_id_version: "keystone-haskett@1".into(),
                    selection_rule_id_version: "24-product-months@1".into(),
                    cohort_membership_digest: cohort,
                    tolerance_id: "KA-RB-03".into(),
                    ordered_value_bearing_evidence: vec![
                        ("cer_m3".into(), format!("{}/{}", vol.cubic_metres.numerator(), vol.cubic_metres.denominator())),
                        ("filed_bbl".into(), filed.to_string()),
                    ],
                });
                CandidateSnapshot {
                    artifact_id: "KA-RB-03".into(),
                    cut_anchor: "anc_ks_1".into(),
                    raw_fixture_digest: *hash(raw_tag).as_bytes(),
                    full_world_root: *hash(raw_tag).as_bytes(),
                    croot,
                    cohort_membership_digest: cohort,
                    provenance_digest: *pin.fingerprint().as_bytes(),
                    diagnostic_digest: *hash(format!("{:?}", vol.signed_relative_residual).as_bytes()).as_bytes(),
                    value_repr: val_str,
                    refusal_code: None,
                }
            }
            Err(e) => CandidateSnapshot {
                artifact_id: "KA-RB-03".into(),
                cut_anchor: "anc_ks_1".into(),
                raw_fixture_digest: *hash(raw_tag).as_bytes(),
                full_world_root: *hash(raw_tag).as_bytes(),
                croot: [0u8; 32],
                cohort_membership_digest: cohort,
                provenance_digest: *pin.fingerprint().as_bytes(),
                diagnostic_digest: [0u8; 32],
                value_repr: String::new(),
                refusal_code: e.refusal_code(),
            },
        }
    };

    let mut eval = LiveDependencyEvaluator::new("commit-ks", "anc_ks_1").unwrap();
    eval.register_manifest(ArtifactDependencyManifest {
        artifact_id: "KA-RB-03".into(),
        recipe_id_version: "keystone-haskett@1".into(),
        selection_rule_id_version: "24-product-months@1".into(),
        tolerance_id: "KA-RB-03".into(),
        edges: vec![
            RegisteredEdge {
                edge_id: "cer.jan_heavy".into(),
                role: EdgeRole::ValueBearing,
                expected: ExpectedPerturbationEffect::ValueAndCrootMove,
                description: "Perturbing Jan heavy CER flow moves cer_barrels and croot".into(),
            },
            RegisteredEdge {
                edge_id: "cer.locator_only".into(),
                role: EdgeRole::Provenance,
                expected: ExpectedPerturbationEffect::ProvenanceOnlyUnchanged,
                description: "Relocating pin locator changes raw+provenance digests, not cer_barrels or croot".into(),
            },
            RegisteredEdge {
                edge_id: "cer.withhold_dec_light".into(),
                role: EdgeRole::Selection,
                expected: ExpectedPerturbationEffect::RefusesCode(270),
                description: "Withholding 1 product-month refuses FPLINE-REF-270".into(),
            },
        ],
    })
    .unwrap();

    let pin_a = mk_pin("cer/haskett_2024_a.csv");
    let pin_b = mk_pin("cer/haskett_2024_b.csv");
    let rows_a = mk_rows(&pin_a, "80.0");
    let rows_pert = mk_rows(&pin_a, "85.0");
    let rows_prov = mk_rows(&pin_b, "80.0");

    let base_s = snap(b"ks-base", &pin_a, &rows_a, 207_000_000);
    let pert_s = snap(b"ks-pert-jan", &pin_a, &rows_pert, 207_000_000);
    let prov_s = snap(b"ks-pert-prov", &pin_b, &rows_prov, 207_000_000);
    let miss_s = snap(b"ks-missing-dec", &pin_a, &rows_a[..23], 207_000_000);

    assert!(eval.evaluate_edge("KA-RB-03", "cer.jan_heavy", &base_s, &pert_s).unwrap().verdict.is_covered());
    assert!(eval.evaluate_edge("KA-RB-03", "cer.locator_only", &base_s, &prov_s).unwrap().verdict.is_covered());
    assert!(eval.evaluate_edge("KA-RB-03", "cer.withhold_dec_light", &base_s, &miss_s).unwrap().verdict.is_covered());

    let receipt = eval.finalize().unwrap();
    assert!(receipt.passed, "{receipt:?}");
    assert_eq!(receipt.covered_edges, 3);
}
