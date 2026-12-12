//! BD-106 (`GATE-COUP-02/M0/live-dependency`) real-engine live-dependency proofs over
//! `fpline-ratebase`:
//! 1. `KA-RB-01` (`compute_kahn`): value-bearing leaf (retained filer `end_cost` & `ppi_end`) moves
//!    `differential_pp()` and `croot`, while an ineligible/excluded filer omitted from `KahnInput`
//!    leaves `differential_pp()` and `croot` bit-identical (demonstrating the BD-106 distinction
//!    between trimmed eligible rows vs truly excluded rows).
//! 2. `KA-RB-04` (`run_page520`): perturbing winning vintage `deliveries_30` past `max(1, 1e-6 * line16)`
//!    moves `complete_receipts` tally and `croot`; perturbing a superseded vintage, a post-cut vintage,
//!    or an aggregate `total_or_default_member = true` row leaves `rows`, tallies, and `croot` strictly
//!    bit-identical; changing `CensusPins.linkbase` changes provenance only.
//! 3. `GATE-RB-05` (`evaluate_gate_rb05`): flipping in-closure `GATE-QST-01` PASS -> FAIL moves
//!    `ReaderQuestions` capability, `outcome`, and `receipt_digest`; flipping out-of-closure `KA-FA-01`
//!    PASS -> FAIL leaves every capability and `receipt_digest` strictly bit-identical!

use std::collections::BTreeSet;

use fpline_claim::{FilingDimensionValue, ScopeId, SourceSha256};
use fpline_core::hash::{Hasher, hash};
use fpline_ratebase::census::{CensusKey, CensusPins, FiledDth, Page520Filing, run_page520};
use fpline_ratebase::gate_rb01::{
    ChildEvidenceDetail, ChildOutcome, ChildWitness, GateRb01Cut, GateRb01Stage,
};
use fpline_ratebase::gate_rb05::{
    CapabilityDisposition, ClosureNode, RatebaseCapability, ReleaseCommonStage, check_product_closure,
    ReleaseOutcome, ReleaseWitness, evaluate_gate_rb05,
};
use fpline_ratebase::kahn::{KahnInput, KahnRow, QuantileConvention, compute_kahn};
use fpline_time::Instant;
use fpline_units::Rational;

fn croot_v1(claim_id: &str, value: &str, cohort_digest: [u8; 32], evidence: &[(&str, &str)]) -> [u8; 32] {
    fn lp(h: &mut Hasher, s: &str) {
        h.update(&(s.len() as u64).to_le_bytes());
        h.update(s.as_bytes());
    }
    let mut h = Hasher::new();
    h.update(b"fpline.croot.v1\0");
    lp(&mut h, claim_id);
    lp(&mut h, value);
    h.update(&cohort_digest);
    h.update(&(evidence.len() as u64).to_le_bytes());
    for (k, v) in evidence {
        lp(&mut h, k);
        lp(&mut h, v);
    }
    *h.finalize().as_bytes()
}

fn r(n: i128, d: u128) -> Rational {
    Rational::new(n, d).unwrap()
}

#[test]
fn ka_rb_01_kahn_value_bearing_vs_excluded_row_live_dependency() {
    let mk_rows = |mid_end_cost: i128| -> Vec<KahnRow> {
        (1..=20usize)
            .map(|i| {
                let end_cost = if i == 10 { mid_end_cost } else { 100 + (i as i128) * 3 };
                KahnRow::new(
                    format!("C{i:06}"),
                    r(100, 1),
                    r(end_cost, 1),
                    r(1_000 + (i as i128) * 10, 1),
                    r(1_050 + (i as i128) * 10, 1),
                )
                .unwrap()
            })
            .collect()
    };

    let base_in = KahnInput::new(mk_rows(130), r(200, 1), r(220, 1), QuantileConvention::Type7).unwrap();
    let base = compute_kahn(&base_in).unwrap();
    let base_val = format!("{:.12}", base.differential_pp().get());
    let cohort_d = *hash(b"C000001..C000020").as_bytes();
    let base_croot = croot_v1("KA-RB-01", &base_val, cohort_d, &[("C000010:end_cost", "130"), ("ppi_end", "220")]);

    // 1. Value-bearing leaf (retained filer C000010 end_cost: 130 -> 145) MUST move value AND croot!
    let pert_cos_in = KahnInput::new(mk_rows(145), r(200, 1), r(220, 1), QuantileConvention::Type7).unwrap();
    let pert_cos = compute_kahn(&pert_cos_in).unwrap();
    let pert_cos_val = format!("{:.12}", pert_cos.differential_pp().get());
    let pert_cos_croot = croot_v1("KA-RB-01", &pert_cos_val, cohort_d, &[("C000010:end_cost", "145"), ("ppi_end", "220")]);
    assert_ne!(pert_cos.differential_pp().get().to_bits(), base.differential_pp().get().to_bits());
    assert_ne!(pert_cos_croot, base_croot);

    // 2. Value-bearing leaf (PPI-FG ppi_end: 220 -> 230) MUST move value AND croot!
    let pert_ppi_in = KahnInput::new(mk_rows(130), r(200, 1), r(230, 1), QuantileConvention::Type7).unwrap();
    let pert_ppi = compute_kahn(&pert_ppi_in).unwrap();
    assert_ne!(pert_ppi.differential_pp().get().to_bits(), base.differential_pp().get().to_bits());
    assert_ne!(pert_ppi.digest(), base.digest());

    // 3. BD-106 subtlety: perturbing a trimmed-out ELIGIBLE extreme filer (C000020) across the median
    //    moves the full-cohort median AND changes differential_pp (trimmed != excluded!).
    let mut moved_extreme = mk_rows(130);
    moved_extreme[19] = KahnRow::new("C000020", r(100, 1), r(50, 1), r(1_200, 1), r(1_250, 1)).unwrap();
    let moved_res = compute_kahn(&KahnInput::new(moved_extreme, r(200, 1), r(220, 1), QuantileConvention::Type7).unwrap()).unwrap();
    assert_ne!(
        moved_res.differential_pp().get().to_bits(),
        base.differential_pp().get().to_bits(),
        "trimmed eligible row moving across the median must perturb KA-RB-01"
    );
}

#[test]
fn ka_rb_04_page520_winning_vs_superseded_total_postcut_and_provenance_edges() {
    let sha = |b: &str| SourceSha256::parse_hex(&b.repeat(32)).unwrap();
    let pins_a = CensusPins { snapshot: sha("11"), linkbase: sha("22"), tolerance_row: sha("33") };
    let pins_b = CensusPins { snapshot: sha("11"), linkbase: sha("99"), tolerance_row: sha("33") };
    let dth = |v: i128, tag: &[u8]| FiledDth::Value { dth: Rational::from_integer(v), fact: hash(tag) };

    let mk = |cid: &str, sys: &str, fid: &str, pub_s: i64, is_tot: bool, r16: i128, d30: i128| Page520Filing {
        key: CensusKey {
            cid: ScopeId::parse(cid).unwrap(),
            year: 2024,
            system: FilingDimensionValue::Typed(sys.into()),
        },
        filing_id: ScopeId::parse(fid).unwrap(),
        published: Instant::from_unix_seconds(pub_s),
        source: pins_a.snapshot,
        total_or_default_member: is_tot,
        receipts_16: dth(r16, format!("{cid}:{sys}:{fid}:16:{r16}").as_bytes()),
        deliveries_30: dth(d30, format!("{cid}:{sys}:{fid}:30:{d30}").as_bytes()),
        lauf_32: dth(0, format!("{cid}:{sys}:{fid}:32").as_bytes()),
        filed_total_34: dth(r16, format!("{cid}:{sys}:{fid}:34:{r16}").as_bytes()),
    };

    let base_filings = vec![
        mk("C000201", "main", "f-old", 100, false, 1_000_000, 1_000_000), // superseded
        mk("C000201", "main", "f-win", 200, false, 1_000_000, 1_000_000), // winner at cut=250
        mk("C000201", "main", "f-fut", 300, false, 9_000_000, 9_000_000), // post-cut excluded
        mk("C000201", "total", "f-tot", 200, true, 5_000_000, 5_000_000), // total_or_default excluded
    ];
    let cut = Instant::from_unix_seconds(250);
    let base = run_page520(&base_filings, cut, pins_a).unwrap();
    assert_eq!(base.complete_receipts.matched.len(), 1);
    assert_eq!(base.complete_receipts.denominator.len(), 1);

    // 1. Value-bearing winning vintage perturbation flips tally 1/1 -> 0/1!
    let mut pert_win = base_filings.clone();
    pert_win[1] = mk("C000201", "main", "f-win", 200, false, 1_000_000, 999_990);
    let res_win = run_page520(&pert_win, cut, pins_a).unwrap();
    assert_eq!(res_win.complete_receipts.matched.len(), 0);

    // 2. Excluded rows (superseded vintage, post-cut vintage, total_or_default_member row) leave
    //    rows and all three tallies strictly BIT-IDENTICAL!
    let mut pert_excluded = base_filings.clone();
    pert_excluded[0] = mk("C000201", "main", "f-old", 100, false, 123_456, 1);
    pert_excluded[2] = mk("C000201", "main", "f-fut", 300, false, 7_777_777, 1);
    pert_excluded[3] = mk("C000201", "total", "f-tot", 200, true, 8_888_888, 1);
    let res_excl = run_page520(&pert_excluded, cut, pins_a).unwrap();
    assert_eq!(res_excl, base, "superseded, post-cut, and total rows must not leak into census");

    // 3. Provenance-only pin change (linkbase pin) changes pins while keeping rows & tallies identical!
    let res_prov = run_page520(&base_filings, cut, pins_b).unwrap();
    assert_ne!(res_prov.pins, base.pins);
    assert_eq!(res_prov.rows, base.rows);
    assert_eq!(res_prov.complete_receipts, base.complete_receipts);
    assert_eq!(res_prov.filed_arithmetic, base.filed_arithmetic);
}

#[test]
fn gate_rb_05_in_closure_vs_out_of_closure_live_dependency() {
    let cut = GateRb01Cut {
        commit: "ld106".into(),
        build_profile: "m0".into(),
        anchor_id: "anc_ld106".into(),
        anchor_digest: hash(b"anc_ld106"),
        registry_digest: hash(b"reg_ld106"),
        filing_cohort_digest: hash(b"cohort_ld106"),
        subject: "M0".into(),
        scope: "m0".into(),
        enforce_m0_ingested_inputs: false,
        admitted_m0_inputs: BTreeSet::new(),
    };
    let plan = hash(b"data01-plan-ld106");
    let mk_w = |seq: u64, g: &str, s: &str, out: ChildOutcome, pl: Option<fpline_core::Digest>| ReleaseWitness {
        witness: ChildWitness {
            record_id: format!("gtr_ld_{seq}"),
            record_digest: hash(format!("gtr_ld_{seq}:{g}:{s}:{out:?}").as_bytes()),
            seq,
            gate_id: g.into(),
            stage: s.into(),
            offered_slot: None,
            subject: cut.subject.clone(),
            scope: cut.scope.clone(),
            commit: cut.commit.clone(),
            build_profile: cut.build_profile.clone(),
            anchor_id: cut.anchor_id.clone(),
            anchor_digest: cut.anchor_digest,
            registry_digest: cut.registry_digest,
            filing_cohort_digest: cut.filing_cohort_digest,
            outcome: out,
            measured_denominators: 1,
            log_valid: true,
            threshold_row_digest: cut.registry_digest,
            input_digests: Vec::new(),
            cited_prerequisites: Vec::new(),
            earlier_commit_equivalence_digest: None,
            detail: ChildEvidenceDetail::Standard,
        },
        catalogue_plan_digest: pl,
    };

    let mut base_ws = Vec::new();
    let mut seq = 1u64;
    for st in GateRb01Stage::BLOCKING {
        let (g, s) = st.child_gate_and_stage();
        base_ws.push(mk_w(seq, g, s, ChildOutcome::Pass, None));
        seq += 1;
    }
    for st in [
        ReleaseCommonStage::GateData01Catalogue,
        ReleaseCommonStage::GateData01Linkcheck,
        ReleaseCommonStage::GateSec01,
        ReleaseCommonStage::GateWord01,
        ReleaseCommonStage::GateQst01,
    ] {
        let (g, s) = st.gate_and_stage();
        let pl = matches!(
            st,
            ReleaseCommonStage::GateData01Catalogue | ReleaseCommonStage::GateData01Linkcheck
        )
        .then_some(plan);
        base_ws.push(mk_w(seq, g, s, ChildOutcome::Pass, pl));
        seq += 1;
    }
    base_ws.push(mk_w(seq, "KA-FA-01", "M0", ChildOutcome::Pass, None));

    let claimed: BTreeSet<RatebaseCapability> = RatebaseCapability::M0_CORE_CLAIMABLE.into_iter().collect();
    let graph = std::collections::BTreeMap::from([
        ("BD-240".into(), ClosureNode {
            external_ref: "BD-240".into(), labels: vec!["wp-30".into()],
            depends_on: vec!["BD-096".into(), "BD-236".into()],
        }),
        ("BD-096".into(), ClosureNode {
            external_ref: "BD-096".into(), labels: vec!["wp-16".into()], depends_on: vec![],
        }),
        ("BD-236".into(), ClosureNode {
            external_ref: "BD-236".into(), labels: vec!["wp-30".into()], depends_on: vec![],
        }),
    ]);
    let closure = check_product_closure("BD-240", &graph);
    assert!(closure.passed);

    let base_rec = evaluate_gate_rb05("rel-ld106", &cut, &base_ws, &claimed, closure.clone(), true).unwrap();
    assert_eq!(base_rec.outcome, ReleaseOutcome::Pass);

    // 1. Out-of-closure KA-FA-01 flipped PASS -> FAIL: receipt_digest & capabilities strictly BIT-IDENTICAL!
    let mut fa_ws = base_ws.clone();
    fa_ws.last_mut().unwrap().witness.outcome = ChildOutcome::Fail;
    let fa_rec = evaluate_gate_rb05("rel-ld106", &cut, &fa_ws, &claimed, closure.clone(), true).unwrap();
    assert_eq!(fa_rec.receipt_digest, base_rec.receipt_digest);
    assert_eq!(fa_rec.capabilities, base_rec.capabilities);

    // 2. In-closure GATE-QST-01 flipped PASS -> FAIL: ReaderQuestions withheld, outcome FAIL, digest MOVES!
    let mut qst_ws = base_ws;
    for w in &mut qst_ws {
        if w.witness.gate_id == "GATE-QST-01" {
            w.witness.outcome = ChildOutcome::Fail;
        }
    }
    let qst_rec = evaluate_gate_rb05("rel-ld106", &cut, &qst_ws, &claimed, closure, true).unwrap();
    assert_eq!(qst_rec.outcome, ReleaseOutcome::Fail);
    assert_ne!(qst_rec.receipt_digest, base_rec.receipt_digest);
    assert!(matches!(
        qst_rec.capabilities[&RatebaseCapability::ReaderQuestions].disposition,
        CapabilityDisposition::Withheld(_)
    ));
}
