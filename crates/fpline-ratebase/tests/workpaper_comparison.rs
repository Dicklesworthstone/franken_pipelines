//! Synthetic workbooks exercise RM26-6 comparison controls. The real
//! Commission workbook bytes and independent frozen manifests are required
//! separately for KA-RB-01.
use fpline_core::hash::hash;
use fpline_ratebase::{
    comparison::{ExpectedRow, ManifestError, ReplayMismatch, Workpaper, WorkpaperManifest,
                 compare_workpaper},
    kahn::{KahnInput, KahnRow, QuantileConvention, compute_kahn},
};
use fpline_units::Rational;

const BYTES: &[u8] = b"synthetic frozen comparison fixture";

fn panel(workpaper: Workpaper, ppi_delta: i128) -> (KahnInput, Vec<ExpectedRow>) {
    let count = workpaper.counts().0;
    let mut rows = Vec::new();
    let mut expected = Vec::new();
    for index in 0..count {
        let cid = format!("C{index:06}");
        // Symmetric, equally spaced growth: the median and both means vanish.
        rows.push(KahnRow::new(
            cid.clone(), Rational::from_integer(2000),
            Rational::from_integer(2001 + (2 * index) as i128 - count as i128),
            Rational::ONE, Rational::ONE,
        ).unwrap());
        // Both specified populations lose twenty rows from each tail.
        expected.push(ExpectedRow {
            cid, base_barrel_miles: Rational::ONE,
            retained: (20..count - 20).contains(&index),
        });
    }
    // Independent target: (1 - answer_pp / 100)^5, rounded once at scale 18.
    let ppi_end = match workpaper {
        Workpaper::Nopr => 1_073_219_506_756_702_603,
        Workpaper::Final => 1_027_701_203_322_288_308,
    };
    let end = Rational::from_decimal(ppi_end + ppi_delta, 18).unwrap();
    (KahnInput::new(rows, Rational::ONE, end, QuantileConvention::Type7).unwrap(), expected)
}

#[test]
fn both_profiles_compare_sets_weights_residual_and_published_rounding() {
    for workpaper in [Workpaper::Nopr, Workpaper::Final] {
        let (input, mut expected) = panel(workpaper, 0);
        expected.reverse();
        let manifest = WorkpaperManifest::new(workpaper, hash(BYTES), input.digest(), expected).unwrap();
        let receipt = compute_kahn(&input).unwrap();
        let result = compare_workpaper(&manifest, BYTES, &receipt).unwrap();
        assert!(result.agrees());
        assert!(result.signed_residual_pp().get().abs() < 1e-10);
        assert_eq!(result.observed_display(), workpaper.published_display());
        assert_eq!(result.receipt_digest(), receipt.digest());
    }
    assert_eq!(Workpaper::Final.answer_cell(), "Exh1!D12");
    assert_eq!(Workpaper::Nopr.accession(), "20251120-3018");
}

#[test]
fn matching_display_does_not_hide_numeric_failure() {
    let (input, rows) = panel(Workpaper::Final, 10_000_000_000);
    let manifest = WorkpaperManifest::new(Workpaper::Final, hash(BYTES), input.digest(), rows).unwrap();
    let result = compare_workpaper(&manifest, BYTES, &compute_kahn(&input).unwrap()).unwrap();
    assert_eq!(result.observed_display(), "-0.55");
    assert!(result.signed_residual_pp().get() < -1e-9);
    assert!(!result.within_tolerance());
    assert!(!result.agrees());
}

#[test]
fn altered_bytes_or_other_endpoint_inputs_refuse_before_numeric_comparison() {
    let (input, rows) = panel(Workpaper::Nopr, 0);
    let manifest = WorkpaperManifest::new(Workpaper::Nopr, hash(BYTES), input.digest(), rows).unwrap();
    let (other, _) = panel(Workpaper::Nopr, 1);
    let receipt = compute_kahn(&other).unwrap();
    assert!(matches!(compare_workpaper(&manifest, b"replaced", &receipt),
        Err(ReplayMismatch::WorkbookBytes { .. })));
    assert!(matches!(compare_workpaper(&manifest, BYTES, &receipt),
        Err(ReplayMismatch::ExtractedInputs { .. })));
}

#[test]
fn matching_counts_and_display_cannot_hide_substitutions() {
    let (input, rows) = panel(Workpaper::Final, 0);
    let receipt = compute_kahn(&input).unwrap();
    let compare = |rows| {
        let manifest = WorkpaperManifest::new(Workpaper::Final, hash(BYTES), input.digest(), rows).unwrap();
        compare_workpaper(&manifest, BYTES, &receipt).unwrap_err()
    };
    let mut changed = rows.clone();
    changed.last_mut().unwrap().cid = "C000999".into();
    assert!(matches!(compare(changed), ReplayMismatch::EligibleCid { .. }));
    let mut changed = rows.clone();
    changed[19].retained = true;
    changed[20].retained = false;
    assert!(matches!(compare(changed), ReplayMismatch::Retention { .. }));
    let mut changed = rows;
    // Same binary64 weight as 1. Exact comparison still distinguishes it.
    changed[0].base_barrel_miles = Rational::new((1 << 60) + 1, 1 << 60).unwrap();
    assert!(matches!(compare(changed), ReplayMismatch::BaseWeight { .. }));
}

#[test]
fn malformed_manifests_and_omitted_eligible_rows_fail_closed() {
    let (input, mut rows) = panel(Workpaper::Final, 0);
    let manifest = |rows| WorkpaperManifest::new(Workpaper::Final, hash(BYTES), input.digest(), rows);
    let good = manifest(rows.clone()).unwrap();
    let short = KahnInput::new(input.rows()[1..].to_vec(), input.ppi_base(), input.ppi_end(),
                               QuantileConvention::Type7).unwrap();
    assert!(matches!(compare_workpaper(&good, BYTES, &compute_kahn(&short).unwrap()),
        Err(ReplayMismatch::EligibleCount { observed: 194, .. })));
    rows[0].cid = rows[1].cid.clone();
    assert!(matches!(manifest(rows.clone()), Err(ManifestError::DuplicateCid(_))));
    rows.pop();
    assert!(matches!(manifest(rows), Err(ManifestError::Counts { .. })));
}
