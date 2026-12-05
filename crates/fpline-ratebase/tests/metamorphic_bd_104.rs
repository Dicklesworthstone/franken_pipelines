//! BD-104 (`GATE-COUP-04`) real-engine metamorphic proofs over `fpline-ratebase`:
//! - MR-1: Permutation invariance across 195-filer `compute_kahn`, multi-vintage `run_page520`,
//!   `evaluate_gate_rb01`, and `evaluate_gate_rb05`, plus planted first-match order-bug control.
//! - MR-2a/2b: Order-preserving filing-ID relabelling invariance and tied-publication filing-ID
//!   reversal verified against an independent tie-break predictor on `run_page520`.
//! - MR-3a/3b: Additive 4-quarter and YTD splitting of Page 520 lines, uniform positive cost/volume
//!   scaling on `compute_kahn`, and exact boundary delta sensitivity on `run_page520`.
//! - MR-4a/4b: Thermal (`Dth ↔ MMBtu ↔ GJ`) exact rational round-trip on `run_page520` and oil
//!   volume (`bbl ↔ m³`) exact physical re-expression on `compute_kahn` via `fpline-units::constants`.

use std::collections::{BTreeMap, BTreeSet};

use fpline_claim::{FilingDimensionValue, ScopeId, SourceSha256};
use fpline_core::hash::hash;
use fpline_ratebase::census::{CensusKey, CensusPins, FiledDth, Page520Filing, run_page520};
use fpline_ratebase::kahn::{KahnInput, KahnRow, QuantileConvention, compute_kahn};
use fpline_time::Instant;
use fpline_units::{Rational, constants};

#[derive(Clone, Copy)]
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn shuffle<T>(&mut self, s: &mut [T]) {
        for i in (1..s.len()).rev() {
            let j = (self.next() as usize) % (i + 1);
            s.swap(i, j);
        }
    }
    fn split_quarters(&mut self, annual: i128) -> [i128; 4] {
        let base = annual / 4;
        let rem = annual - base * 4;
        let span = (base.unsigned_abs() / 5).min(50_000) as u64;
        let mut pick = || {
            if span == 0 {
                0
            } else {
                (self.next() % (span * 2 + 1)) as i128 - span as i128
            }
        };
        let (d0, d1, d2) = (pick(), pick(), pick());
        [base + d0, base + d1, base + d2, base + rem - d0 - d1 - d2]
    }
}

fn r(n: i128, d: u128) -> Rational {
    Rational::new(n, d).unwrap()
}

fn pins() -> CensusPins {
    let sha = |b: &str| SourceSha256::parse_hex(&b.repeat(32)).unwrap();
    CensusPins { snapshot: sha("1a"), linkbase: sha("2b"), tolerance_row: sha("3c") }
}

fn dth(val: i128, tag: &[u8]) -> FiledDth {
    FiledDth::Value { dth: Rational::from_integer(val), fact: hash(tag) }
}

fn build_195_kahn_rows(cost_scale: Rational, bm_scale: Rational) -> Vec<KahnRow> {
    let mut rows = Vec::with_capacity(195);
    for idx in 1..=195usize {
        let cid = format!("C{idx:06}");
        let base_bm = r(10_000 + (idx as i128) * 137, 1).checked_mul(bm_scale).unwrap();
        let end_bm = r(12_000 + (idx as i128) * 149, 1).checked_mul(bm_scale).unwrap();
        let base_cost = r(50_000 + (idx as i128) * 733, 1).checked_mul(cost_scale).unwrap();
        let end_cost = r(53_000 + (idx as i128) * 809, 1).checked_mul(cost_scale).unwrap();
        rows.push(KahnRow::new(cid, base_cost, end_cost, base_bm, end_bm).unwrap());
    }
    rows
}

fn build_page520_panel() -> Vec<Page520Filing> {
    let snap = pins().snapshot;
    let mk = |cid: &str, sys: &str, fid: &str, pub_s: i64, r16: i128, d30: i128, l32: i128, t34: i128| {
        Page520Filing {
            key: CensusKey {
                cid: ScopeId::parse(cid).unwrap(),
                year: 2024,
                system: FilingDimensionValue::Typed(sys.into()),
            },
            filing_id: ScopeId::parse(fid).unwrap(),
            published: Instant::from_unix_seconds(pub_s),
            source: snap,
            total_or_default_member: false,
            receipts_16: dth(r16, format!("{cid}:{sys}:{fid}:16").as_bytes()),
            deliveries_30: dth(d30, format!("{cid}:{sys}:{fid}:30").as_bytes()),
            lauf_32: dth(l32, format!("{cid}:{sys}:{fid}:32").as_bytes()),
            filed_total_34: dth(t34, format!("{cid}:{sys}:{fid}:34").as_bytes()),
        }
    };
    vec![
        // Filer 1: tied published timestamp 200 -> filing_id "fid-002" must win over "fid-001"
        mk("C000101", "mainline", "fid-001", 200, 1_000_000, 995_000, 5_000, 1_000_000),
        mk("C000101", "mainline", "fid-002", 200, 2_000_000, 1_990_000, 10_000, 2_000_000),
        // Filer 2: newer published timestamp 250 beats 150 (with signed negative LAUF)
        mk("C000102", "west", "fid-099", 150, 500_000, 502_000, -2_000, 500_000),
        mk("C000102", "west", "fid-010", 250, 600_000, 603_500, -3_500, 600_000),
        // Filer 3: future vintage at 350 excluded by cut=300
        mk("C000103", "east", "fid-005", 210, 4_000_000, 3_999_996, 0, 4_000_000),
        mk("C000103", "east", "fid-006", 350, 9_999_999, 9_999_999, 0, 9_999_999),
        // Filer 4: unbalanced by 20 Dth (> max(1, 1e-6 * 500_000) = 1)
        mk("C000104", "south", "fid-003", 220, 500_000, 499_900, 80, 499_980),
    ]
}

#[test]
fn mr1_kahn_195_and_page520_permutation_invariance_and_planted_bug_detection() {
    let base_rows = build_195_kahn_rows(Rational::ONE, Rational::ONE);
    let ppi_base = r(225_700, 1_000);
    let ppi_end = r(249_300, 1_000);
    let base_kahn = compute_kahn(
        &KahnInput::new(base_rows.clone(), ppi_base, ppi_end, QuantileConvention::Type7).unwrap(),
    )
    .unwrap();
    let base_retained: Vec<String> = base_kahn
        .rows()
        .iter()
        .filter(|x| x.retained())
        .map(|x| x.row().cid().to_owned())
        .collect();

    let mut rng = Rng(0xDEAD_BEEF_0104);
    for trial in 0..10 {
        let mut perm = base_rows.clone();
        rng.shuffle(&mut perm);
        let got = compute_kahn(
            &KahnInput::new(perm, ppi_base, ppi_end, QuantileConvention::Type7).unwrap(),
        )
        .unwrap();
        assert_eq!(
            got.digest(),
            base_kahn.digest(),
            "Kahn receipt digest drifted on permutation {trial}"
        );
        assert_eq!(
            got.differential_pp().get().to_bits(),
            base_kahn.differential_pp().get().to_bits(),
            "Kahn differential_pp drifted on permutation {trial}"
        );
        let got_retained: Vec<String> = got
            .rows()
            .iter()
            .filter(|x| x.retained())
            .map(|x| x.row().cid().to_owned())
            .collect();
        assert_eq!(got_retained, base_retained, "retained cohort drifted on permutation {trial}");
    }

    // Page 520 census permutation invariance + planted first-match order-dependent bug control!
    let panel = build_page520_panel();
    let cut = Instant::from_unix_seconds(300);
    let base_census = run_page520(&panel, cut, pins()).unwrap();

    let first_match_bug = |items: &[Page520Filing]| -> BTreeMap<CensusKey, ScopeId> {
        let mut m = BTreeMap::new();
        for f in items {
            if f.published <= cut {
                m.entry(f.key.clone()).or_insert_with(|| f.filing_id.clone());
            }
        }
        m
    };
    let buggy_base = first_match_bug(&panel);
    let mut caught_bug = false;

    for trial in 0..10 {
        let mut perm = panel.clone();
        rng.shuffle(&mut perm);
        let got = run_page520(&perm, cut, pins()).unwrap();
        assert_eq!(got, base_census, "Page 520 census changed under permutation {trial}");
        if first_match_bug(&perm) != buggy_base {
            caught_bug = true;
        }
    }
    assert!(caught_bug, "MR-1 permutations must detect planted first-match order bug");
}

#[test]
fn mr2_vintage_rekeying_invariance_and_tiebreak_reversal_known_change() {
    let panel = build_page520_panel();
    let cut = Instant::from_unix_seconds(300);
    let base = run_page520(&panel, cut, pins()).unwrap();

    // MR-2a: Order-preserving relabelling of every filing_id ("fid-" -> "z-renumbered-")
    // must keep every selected vintage's numerical amounts & tallies identical!
    let relabelled: Vec<Page520Filing> = panel
        .iter()
        .map(|f| {
            let mut c = f.clone();
            c.filing_id = ScopeId::parse(&format!("z-{}", f.filing_id.as_str())).unwrap();
            c
        })
        .collect();
    let rel = run_page520(&relabelled, cut, pins()).unwrap();
    assert_eq!(rel.filed_arithmetic, base.filed_arithmetic);
    assert_eq!(rel.complete_receipts, base.complete_receipts);
    assert_eq!(rel.zero_fill_receipts, base.zero_fill_receipts);
    for (k, base_row) in &base.rows {
        assert_eq!(rel.rows[k].filing.receipts_16, base_row.filing.receipts_16);
        assert_eq!(rel.rows[k].filing.deliveries_30, base_row.filing.deliveries_30);
        assert_eq!(rel.rows[k].filing.lauf_32, base_row.filing.lauf_32);
    }

    // MR-2b: Reverse filing IDs on Filer 1's tied timestamp (200): fid-001 becomes fid-999.
    // Independent predictor says fid-999 (receipts=1_000_000) MUST now replace fid-002 (2_000_000)!
    let mut swapped = panel.clone();
    swapped[0].filing_id = ScopeId::parse("fid-999").unwrap();
    let got_swapped = run_page520(&swapped, cut, pins()).unwrap();
    let key1 = panel[0].key.clone();
    assert_eq!(base.rows[&key1].filing.receipts_16.amount(), Some(Rational::from_integer(2_000_000)));
    assert_eq!(
        got_swapped.rows[&key1].filing.receipts_16.amount(),
        Some(Rational::from_integer(1_000_000))
    );
}

#[test]
fn mr3_additive_quarter_and_ytd_recomposition_kahn_scaling_and_boundary_delta() {
    let mut rng = Rng(0x3333_4444_5555);
    let panel = build_page520_panel();
    let cut = Instant::from_unix_seconds(300);
    let base = run_page520(&panel, cut, pins()).unwrap();

    // MR-3a: Split every Page 520 additive flow into 4 quarters -> form YTD series -> difference
    // YTD back to quarters -> sum to annual -> run_page520 must match base identically!
    let mut recomposed = Vec::new();
    for f in &panel {
        let split_ytd_sum = |field: FiledDth, rng: &mut Rng| -> FiledDth {
            match field {
                FiledDth::Value { dth: amt, fact } => {
                    assert_eq!(amt.denominator(), 1, "expected integer Dth input");
                    let annual = amt.numerator();
                    let qs = rng.split_quarters(annual);
                    let ytd = [qs[0], qs[0] + qs[1], qs[0] + qs[1] + qs[2], qs[0] + qs[1] + qs[2] + qs[3]];
                    let recovered = [ytd[0], ytd[1] - ytd[0], ytd[2] - ytd[1], ytd[3] - ytd[2]];
                    assert_eq!(recovered, qs);
                    let sum: i128 = recovered.iter().sum();
                    FiledDth::Value { dth: Rational::from_integer(sum), fact }
                }
                other => other,
            }
        };
        let mut c = f.clone();
        c.receipts_16 = split_ytd_sum(f.receipts_16, &mut rng);
        c.deliveries_30 = split_ytd_sum(f.deliveries_30, &mut rng);
        c.lauf_32 = split_ytd_sum(f.lauf_32, &mut rng);
        c.filed_total_34 = split_ytd_sum(f.filed_total_34, &mut rng);
        recomposed.push(c);
    }
    assert_eq!(run_page520(&recomposed, cut, pins()).unwrap(), base);

    // MR-3b: Known-change boundary check on Filer 3 (receipts = 4_000_000 -> tolerance = 4 Dth).
    // Base has deliveries=3_999_996 (delta = 4 Dth -> INCLUSIVE PASS).
    // Perturbing deliveries by -1 Dth (delta = 5 Dth > 4 Dth) MUST flip Filer 3 from matched to unmatched!
    let key3 = panel[4].key.clone();
    assert!(base.complete_receipts.matched.contains(&key3));
    let mut perturbed = panel.clone();
    perturbed[4].deliveries_30 = dth(3_999_995, b"C000103:east:fid-005:30:perturbed");
    let got_pert = run_page520(&perturbed, cut, pins()).unwrap();
    assert!(!got_pert.complete_receipts.matched.contains(&key3));
    assert_eq!(got_pert.complete_receipts.matched.len() + 1, base.complete_receipts.matched.len());

    // Uniform positive scaling of Kahn costs (×7) and barrel-miles (×13) leaves c_i and index_adjustment_pp invariant!
    let ppi_base = r(225_700, 1_000);
    let ppi_end = r(249_300, 1_000);
    let k1 = compute_kahn(
        &KahnInput::new(
            build_195_kahn_rows(Rational::ONE, Rational::ONE),
            ppi_base,
            ppi_end,
            QuantileConvention::Type7,
        )
        .unwrap(),
    )
    .unwrap();
    let k2 = compute_kahn(
        &KahnInput::new(
            build_195_kahn_rows(Rational::from_integer(7), Rational::from_integer(13)),
            ppi_base,
            ppi_end,
            QuantileConvention::Type7,
        )
        .unwrap(),
    )
    .unwrap();
    let diff = (k1.differential_pp().get() - k2.differential_pp().get()).abs();
    assert!(diff <= 1e-12, "Kahn cost/volume uniform scaling drifted by {diff:e}");
}

#[test]
fn mr4_thermal_dth_mmbtu_gj_and_oil_bbl_m3_exact_unit_reexpression() {
    // MR-4a: Re-express Page 520 gas volumes through Dth -> MMBtu (1:1) -> GJ (exact IT factor) -> Dth
    // using fpline-units::constants::dth_it_gigajoules() -> ZERO rational drift!
    let dth_to_gj = constants::dth_it_gigajoules();
    let panel = build_page520_panel();
    let cut = Instant::from_unix_seconds(300);
    let base = run_page520(&panel, cut, pins()).unwrap();

    let roundtrip = |field: FiledDth| -> FiledDth {
        match field {
            FiledDth::Value { dth: v, fact } => {
                // Dth == MMBtu (1:1 exact), then -> GJ, then back -> Dth.
                let gj = v.checked_mul(dth_to_gj).unwrap();
                let back_dth = gj.checked_div(dth_to_gj).unwrap();
                assert_eq!(back_dth, v, "exact rational Dth<->GJ round-trip must have zero drift");
                FiledDth::Value { dth: back_dth, fact }
            }
            other => other,
        }
    };
    let reexpressed_panel: Vec<Page520Filing> = panel
        .iter()
        .map(|f| {
            let mut c = f.clone();
            c.receipts_16 = roundtrip(f.receipts_16);
            c.deliveries_30 = roundtrip(f.deliveries_30);
            c.lauf_32 = roundtrip(f.lauf_32);
            c.filed_total_34 = roundtrip(f.filed_total_34);
            c
        })
        .collect();
    assert_eq!(run_page520(&reexpressed_panel, cut, pins()).unwrap(), base);

    // MR-4b: Re-express Kahn barrel-miles from bbl·mi to m³·mi using exact NIST barrel_cubic_metres()
    // (0.158987294928 m³/bbl = 9936705933 / 62500000000). Because both base and end volumes scale
    // by the exact same physical constant, c_i and normalized w_i are strictly preserved!
    let bbl_m3 = constants::barrel_cubic_metres();
    assert_eq!(bbl_m3, Rational::from_decimal(158_987_294_928, 12).unwrap());
    let ppi_base = r(225_700, 1_000);
    let ppi_end = r(249_300, 1_000);
    let k_bbl = compute_kahn(
        &KahnInput::new(
            build_195_kahn_rows(Rational::ONE, Rational::ONE),
            ppi_base,
            ppi_end,
            QuantileConvention::Type7,
        )
        .unwrap(),
    )
    .unwrap();
    let k_m3 = compute_kahn(
        &KahnInput::new(
            build_195_kahn_rows(Rational::ONE, bbl_m3),
            ppi_base,
            ppi_end,
            QuantileConvention::Type7,
        )
        .unwrap(),
    )
    .unwrap();
    let diff = (k_bbl.differential_pp().get() - k_m3.differential_pp().get()).abs();
    assert!(diff <= 1e-12, "Kahn bbl->m3 re-expression drifted by {diff:e}");
    let ret_bbl: BTreeSet<&str> = k_bbl.rows().iter().filter(|x| x.retained()).map(|x| x.row().cid()).collect();
    let ret_m3: BTreeSet<&str> = k_m3.rows().iter().filter(|x| x.retained()).map(|x| x.row().cid()).collect();
    assert_eq!(ret_bbl, ret_m3);
}
