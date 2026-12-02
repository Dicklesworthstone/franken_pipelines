//! Independent synthetic regressions for the BD-076 shared Kahn calculation.
//!
//! `fixtures/kahn_reference.py` derives the frozen numeric answers with exact
//! Python Fraction statistics and 100-digit Decimal Newton fifth roots. It never
//! calls this crate or its deterministic binary64/libm implementation. These are
//! authored specification cases, not the sealed BD-060 workbooks, their CID
//! populations, or evidence that KA-RB-01 or a production gate has passed.

use fpline_ratebase::kahn::{KahnInput, KahnReceipt, KahnRow, QuantileConvention, compute_kahn};
use fpline_units::Rational;
use std::cmp::Ordering;

const TIE_GROWTH_PERCENT: [i128; 10] = [0, 0, 1, 2, 3, 4, 5, 6, 7, 8];
const TIE_EXPECTED_PP: f64 = 0.639_880_614_207_606_3;
const WEIGHTED_EXPECTED_PP: f64 = -1.714_882_412_660_647_7;
const COPRIME_195_EXPECTED_PP: f64 = -8.118_185_024_206_562;
const COPRIME_196_EXPECTED_PP: f64 = -8.117_368_419_959_727;
const SIGNED_EXPECTED_PP: f64 = -82.640_344_387_454_5;

fn r(numerator: i128, denominator: u128) -> Rational {
    Rational::new(numerator, denominator).unwrap()
}

fn cid(index: usize) -> String {
    format!("C{index:06}")
}

fn cids(first: usize, last: usize) -> Vec<String> {
    (first..=last).map(cid).collect()
}

fn input(rows: Vec<KahnRow>, ppi_base: Rational, ppi_end: Rational) -> KahnInput {
    KahnInput::new(rows, ppi_base, ppi_end, QuantileConvention::Type7).unwrap()
}

fn equal_volume_row(index: usize, base_cost: i128, end_cost: i128) -> KahnRow {
    KahnRow::new(
        cid(index),
        r(base_cost, 1),
        r(end_cost, 1),
        Rational::ONE,
        Rational::ONE,
    )
    .unwrap()
}

fn tie_input() -> KahnInput {
    input(
        TIE_GROWTH_PERCENT
            .iter()
            .enumerate()
            .map(|(index, growth)| equal_volume_row(index + 1, 100, 100 + growth))
            .collect(),
        Rational::ONE,
        Rational::ONE,
    )
}

fn retained(receipt: &KahnReceipt) -> Vec<String> {
    receipt
        .rows()
        .iter()
        .filter(|row| row.retained())
        .map(|row| row.row().cid().to_owned())
        .collect()
}

fn close(actual: f64, expected: f64, absolute: f64) {
    assert!(actual.is_finite(), "non-finite numeric output: {actual}");
    assert!(
        (actual - expected).abs() <= absolute,
        "actual {actual:.17e}, independent expected {expected:.17e}, absolute tolerance {absolute:e}",
    );
}

/// Distinct source endpoint volumes make using end-year rather than base-year
/// weights detectably wrong while preserving the deliberately chosen growth.
fn weighted_input(money_scale: i128, volume_scale: i128) -> KahnInput {
    let rows = TIE_GROWTH_PERCENT
        .iter()
        .enumerate()
        .map(|(index, growth)| {
            let base_bm = 10 + index as i128;
            let end_bm = 1000 - 7 * index as i128;
            KahnRow::new(
                cid(index + 1),
                r(base_bm * 100 * money_scale, 1),
                r(end_bm * (100 + growth) * money_scale, 1),
                r(base_bm * volume_scale, 1),
                r(end_bm * volume_scale, 1),
            )
            .unwrap()
        })
        .collect();
    input(rows, r(8, 1), r(9, 1))
}

fn coprime_input(count: usize) -> KahnInput {
    let mut rows = Vec::new();
    let mut candidate = 10007_i128;
    while rows.len() < count {
        let mut divisor = 2_i128;
        let mut prime = true;
        while divisor * divisor <= candidate {
            if candidate % divisor == 0 {
                prime = false;
                break;
            }
            divisor += 1;
        }
        if prime {
            let index = rows.len();
            let weight = r(1000 + 17 * index as i128, 1);
            rows.push(
                KahnRow::new(
                    cid(index + 1),
                    r(candidate, 1),
                    r(candidate + index as i128 + 1, 1),
                    weight,
                    weight,
                )
                .unwrap(),
            );
        }
        candidate += 1;
    }
    input(rows, r(100, 1), r(149, 1))
}

#[test]
fn full_cohort_median_and_inclusive_trim_match_asymmetric_tie_specification() {
    let receipt = compute_kahn(&tie_input()).unwrap();
    assert_eq!(receipt.eligible_count(), 10);
    assert_eq!(receipt.retained_count(), 9);
    assert_eq!(retained(&receipt), cids(1, 9));
    assert_eq!(
        receipt.lower_quantile().exact_value().unwrap(),
        Rational::ZERO
    );
    assert_eq!(receipt.upper_quantile().exact_value().unwrap(), r(71, 1000));
    assert_eq!(receipt.full_median().exact_value().unwrap(), r(7, 200));
    assert_eq!(receipt.band_median().exact_value().unwrap(), r(3, 100));
    close(receipt.statistics().full_median.get(), 0.035, 1e-16);
    close(receipt.statistics().band_median.get(), 0.030, 1e-16);
    close(receipt.statistics().trimmed_mean.get(), 7.0 / 225.0, 1e-16);
    close(
        receipt.statistics().weighted_trimmed_mean.get(),
        7.0 / 225.0,
        1e-16,
    );
    close(receipt.differential_pp().get(), TIE_EXPECTED_PP, 1e-11);
}

#[test]
fn inclusive_upper_ties_are_kept_as_well_as_lower_ties() {
    let growth = [-8, -7, -6, -5, -4, -3, -2, -1, 0, 0];
    let rows = growth
        .iter()
        .enumerate()
        .map(|(index, value)| equal_volume_row(index + 1, 100, 100 + value))
        .collect();
    let receipt = compute_kahn(&input(rows, Rational::ONE, Rational::ONE)).unwrap();
    assert_eq!(receipt.retained_count(), 9);
    assert_eq!(retained(&receipt), cids(2, 10));
    assert_eq!(
        receipt.lower_quantile().exact_value().unwrap(),
        r(-71, 1000)
    );
    assert_eq!(
        receipt.upper_quantile().exact_value().unwrap(),
        Rational::ZERO
    );
    assert_eq!(receipt.full_median().exact_value().unwrap(), r(-7, 200));
    assert_eq!(receipt.band_median().exact_value().unwrap(), r(-3, 100));
}

#[test]
fn annualization_precedes_averaging_and_band_median_is_only_a_witness() {
    let receipt = compute_kahn(&tie_input()).unwrap();
    let annual = receipt.annualized();
    close(annual.full_median.get(), 0.006_904_008_883_702_646_6, 1e-14);
    close(
        annual.trimmed_mean.get(),
        0.006_146_204_771_262_770_6,
        1e-14,
    );
    close(
        annual.weighted_trimmed_mean.get(),
        0.006_146_204_771_262_770_6,
        1e-14,
    );
    close(annual.ppi.get(), 0.0, 1e-16);
    close(100.0 * annual.mean.get(), TIE_EXPECTED_PP, 1e-11);
    // Independent Decimal reference for annualize(mean(s1,s2,s3)), the wrong order.
    let wrong_operation_order = 0.639_905_981_265_426_2;
    assert!((receipt.differential_pp().get() - wrong_operation_order).abs() > 1e-5);
    // The unequal full and trimmed medians are asserted above; they cannot be
    // exchanged without changing the independent expected final differential.
    assert_ne!(
        receipt.statistics().full_median,
        receipt.statistics().band_median
    );
}

#[test]
fn quantiles_use_linear_type7_interpolation_and_exclude_type6() {
    let rows = (0..10)
        .map(|index| equal_volume_row(index + 1, 10, 10 + index as i128))
        .collect();
    let source = input(rows, Rational::ONE, Rational::ONE);
    let receipt = compute_kahn(&source).unwrap();
    let low = receipt.lower_quantile();
    let high = receipt.upper_quantile();
    assert_eq!(low.lower(), r(0, 1));
    assert_eq!(low.upper(), r(1, 10));
    assert_eq!(low.fraction(), r(9, 10));
    assert_eq!(high.lower(), r(8, 10));
    assert_eq!(high.upper(), r(9, 10));
    assert_eq!(high.fraction(), r(1, 10));
    assert_eq!(low.exact_value().unwrap(), r(9, 100));
    assert_eq!(high.exact_value().unwrap(), r(81, 100));
    assert_eq!(retained(&receipt), cids(2, 9));
    assert!(
        KahnInput::new(
            source.rows().to_vec(),
            Rational::ONE,
            Rational::ONE,
            QuantileConvention::Type6
        )
        .is_err()
    );
}

#[test]
fn distinct_type7_cohorts_have_196_156_and_195_155_counts() {
    for (eligible, retained_count, last) in [(196, 156, 176), (195, 155, 175)] {
        let rows = (1..=eligible)
            .map(|index| equal_volume_row(index, 1000, 1000 + index as i128))
            .collect();
        let receipt = compute_kahn(&input(rows, Rational::ONE, Rational::ONE)).unwrap();
        assert_eq!(receipt.eligible_count(), eligible);
        assert_eq!(receipt.retained_count(), retained_count);
        assert_eq!(retained(&receipt), cids(21, last));
    }
}

#[test]
fn exact_quantile_membership_survives_binary64_aliasing() {
    let scale = 10_i128.pow(30);
    let rows = (0..10)
        .map(|index| equal_volume_row(index + 1, scale, 2 * scale + index as i128))
        .collect();
    let receipt = compute_kahn(&input(rows, Rational::ONE, Rational::ONE)).unwrap();
    // Every c_i rounds to 1.0 in binary64. Float sorting or float thresholds
    // would retain all ten; exact source arithmetic must retain only eight.
    assert_eq!(receipt.lower_quantile().value().get(), 1.0);
    assert_eq!(receipt.upper_quantile().value().get(), 1.0);
    assert_eq!(retained(&receipt), cids(2, 9));
    assert_eq!(receipt.retained_count(), 8);
    assert_eq!(
        receipt.lower_quantile().compare(Rational::ONE),
        Ordering::Greater
    );
    assert_eq!(
        receipt
            .upper_quantile()
            .compare(r(scale + 9, scale as u128)),
        Ordering::Less
    );
}

#[test]
fn equal_values_preserve_every_cid_at_both_inclusive_boundaries() {
    let rows = (1..=196)
        .map(|index| equal_volume_row(index, 1, 32))
        .collect();
    let receipt = compute_kahn(&input(rows, Rational::ONE, Rational::ONE)).unwrap();
    assert_eq!(receipt.retained_count(), 196);
    assert_eq!(retained(&receipt), cids(1, 196));
    assert_eq!(receipt.lower_quantile().exact_value().unwrap(), r(31, 1));
    assert_eq!(receipt.upper_quantile().exact_value().unwrap(), r(31, 1));
    close(receipt.differential_pp().get(), 100.0, 1e-12);
}

#[test]
fn weighted_mean_uses_base_year_barrel_miles_and_actual_endpoint_costs() {
    let receipt = compute_kahn(&weighted_input(1, 1)).unwrap();
    for (result, expected) in receipt.rows().iter().zip(TIE_GROWTH_PERCENT) {
        assert_eq!(result.growth(), r(expected, 100));
        assert_ne!(
            result.row().base_barrel_miles(),
            result.row().end_barrel_miles()
        );
    }
    close(
        receipt.statistics().weighted_trimmed_mean.get(),
        8.0 / 225.0,
        1e-16,
    );
    close(
        receipt.annualized().ppi.get(),
        0.023_836_255_539_609_648,
        1e-14,
    );
    assert_eq!(receipt.ppi_growth(), r(1, 8));
    close(receipt.differential_pp().get(), WEIGHTED_EXPECTED_PP, 1e-11);
}

#[test]
fn exact_money_and_volume_rescaling_preserve_the_calculation() {
    let original = compute_kahn(&weighted_input(1, 1)).unwrap();
    for (money, volume) in [(100, 1), (1, 1_000_000), (10_000, 1_000_000)] {
        let scaled = compute_kahn(&weighted_input(money, volume)).unwrap();
        assert_eq!(retained(&scaled), retained(&original));
        for (left, right) in original.rows().iter().zip(scaled.rows()) {
            assert_eq!(left.growth(), right.growth());
        }
        assert_eq!(
            scaled.lower_quantile().exact_value().unwrap(),
            original.lower_quantile().exact_value().unwrap()
        );
        assert_eq!(
            scaled.upper_quantile().exact_value().unwrap(),
            original.upper_quantile().exact_value().unwrap()
        );
        close(scaled.differential_pp().get(), WEIGHTED_EXPECTED_PP, 1e-11);
    }
}

#[test]
fn realistic_coprime_cohorts_do_not_overflow_representable_means() {
    for (count, expected, last) in [
        (195, COPRIME_195_EXPECTED_PP, 175),
        (196, COPRIME_196_EXPECTED_PP, 176),
    ] {
        let receipt = compute_kahn(&coprime_input(count)).unwrap();
        assert_eq!(receipt.eligible_count(), count);
        assert_eq!(retained(&receipt), cids(21, last));
        close(receipt.differential_pp().get(), expected, 1e-11);
        close(
            receipt.annualized().ppi.get(),
            0.083_021_937_440_528_8,
            1e-14,
        );
    }
}

#[test]
fn filer_arrival_order_preserves_bytes_cid_sets_and_calculation() {
    let source = coprime_input(196);
    let original = compute_kahn(&source).unwrap();
    let mut reversed = source.rows().to_vec();
    reversed.reverse();
    let mut rotated = source.rows().to_vec();
    rotated.rotate_left(73);
    for rows in [reversed, rotated] {
        let reordered = input(rows, source.ppi_base(), source.ppi_end());
        let receipt = compute_kahn(&reordered).unwrap();
        assert_eq!(reordered.digest(), source.digest());
        assert_eq!(receipt.input_digest(), source.digest());
        assert_eq!(receipt.digest(), original.digest());
        assert_eq!(
            receipt.differential_pp().to_bits(),
            original.differential_pp().to_bits()
        );
        assert_eq!(receipt.statistics(), original.statistics());
        assert_eq!(receipt.annualized(), original.annualized());
        assert_eq!(retained(&receipt), retained(&original));
    }
}

#[test]
fn signed_cost_declines_remain_signed_and_ppi_is_annualized_separately() {
    let growth = [-90, -75, -50, 0, 10, 50, 100, 300, 800, 1500];
    let rows = growth
        .iter()
        .enumerate()
        .map(|(index, growth)| {
            let weight = r(index as i128 + 1, 1);
            KahnRow::new(
                cid(index + 1),
                r(100, 1),
                r(100 + growth, 1),
                weight,
                weight,
            )
            .unwrap()
        })
        .collect();
    let receipt = compute_kahn(&input(rows, Rational::ONE, r(32, 1))).unwrap();
    assert_eq!(retained(&receipt), cids(2, 9));
    assert_eq!(receipt.full_median().exact_value().unwrap(), r(3, 10));
    close(
        receipt.statistics().trimmed_mean.get(),
        227.0 / 160.0,
        1e-14,
    );
    close(
        receipt.statistics().weighted_trimmed_mean.get(),
        207.0 / 88.0,
        1e-14,
    );
    close(receipt.annualized().ppi.get(), 1.0, 1e-14);
    close(receipt.differential_pp().get(), SIGNED_EXPECTED_PP, 1e-11);
}

#[test]
fn unchanged_cost_and_ppi_have_zero_differential() {
    let rows = (1..=5).map(|index| equal_volume_row(index, 1, 1)).collect();
    let receipt = compute_kahn(&input(rows, r(123, 10), r(123, 10))).unwrap();
    assert_eq!(receipt.differential_pp().get(), 0.0);
    assert_eq!(receipt.differential_pp().to_bits(), 0);
    assert_eq!(receipt.retained_count(), 5);
}

#[test]
fn reported_zero_ending_cost_is_a_real_minus_one_growth() {
    let rows = (1..=5)
        .map(|index| equal_volume_row(index, 100, 0))
        .collect();
    let receipt = compute_kahn(&input(rows, Rational::ONE, Rational::ONE)).unwrap();
    assert!(receipt.rows().iter().all(|row| row.growth() == r(-1, 1)));
    close(receipt.annualized().mean.get(), -1.0, 1e-15);
    close(receipt.differential_pp().get(), -100.0, 1e-12);
}

#[test]
fn positive_growth_factors_are_not_erased_when_growth_rounds_to_minus_one() {
    let scale = 10_i128.pow(20);
    let rows = (1..=5)
        .map(|index| equal_volume_row(index, scale, 1))
        .collect();
    let receipt = compute_kahn(&input(rows, Rational::ONE, Rational::ONE)).unwrap();
    assert_eq!(receipt.statistics().full_median.get(), -1.0);
    assert_eq!(receipt.rows()[0].growth(), r(1 - scale, scale as u128));
    // (10^-20)^(1/5) - 1 = 10^-4 - 1, exactly. Adding one to the
    // rounded growth diagnostic would erase the positive factor entirely.
    close(receipt.annualized().full_median.get(), -0.9999, 1e-15);
    close(receipt.annualized().trimmed_mean.get(), -0.9999, 1e-15);
    close(
        receipt.annualized().weighted_trimmed_mean.get(),
        -0.9999,
        1e-15,
    );
    close(receipt.differential_pp().get(), -99.99, 1e-11);
}

#[test]
fn equally_small_cost_and_ppi_factors_cancel_without_an_artificial_differential() {
    let scale = 10_i128.pow(20);
    let rows = (1..=5)
        .map(|index| equal_volume_row(index, scale, 1))
        .collect();
    let receipt = compute_kahn(&input(rows, r(scale, 1), Rational::ONE)).unwrap();
    close(receipt.annualized().mean.get(), -0.9999, 1e-15);
    close(receipt.annualized().ppi.get(), -0.9999, 1e-15);
    close(receipt.differential_pp().get(), 0.0, 1e-11);
}

#[test]
fn duplicate_and_empty_cohorts_refuse_without_silent_filtering() {
    assert!(
        KahnInput::new(
            Vec::new(),
            Rational::ONE,
            Rational::ONE,
            QuantileConvention::Type7
        )
        .is_err()
    );
    let row = equal_volume_row(1, 100, 110);
    assert!(
        KahnInput::new(
            vec![row.clone(), row],
            Rational::ONE,
            Rational::ONE,
            QuantileConvention::Type7
        )
        .is_err()
    );
}

#[test]
fn empty_inclusive_trim_refuses_instead_of_manufacturing_a_mean() {
    let rows = vec![equal_volume_row(1, 100, 100), equal_volume_row(2, 100, 200)];
    let source = input(rows, Rational::ONE, Rational::ONE);
    assert!(compute_kahn(&source).is_err());
}

#[test]
fn invalid_endpoint_domains_and_unsupported_cids_refuse() {
    let one = Rational::ONE;
    for (base_cost, end_cost, base_bm, end_bm) in [
        (Rational::ZERO, one, one, one),
        (r(-1, 1), one, one, one),
        (one, r(-1, 1), one, one),
        (one, one, Rational::ZERO, one),
        (one, one, one, Rational::ZERO),
        (one, one, r(-1, 1), one),
        (one, one, one, r(-1, 1)),
    ] {
        assert!(KahnRow::new("C000001", base_cost, end_cost, base_bm, end_bm).is_err());
    }
    for invalid in ["", "c000001", "C00001", "C0000001", "C00A001", " C000001"] {
        assert!(KahnRow::new(invalid, one, one, one, one).is_err());
    }
    for (base_ppi, end_ppi) in [
        (Rational::ZERO, one),
        (one, Rational::ZERO),
        (r(-1, 1), one),
        (one, r(-1, 1)),
    ] {
        assert!(
            KahnInput::new(
                vec![equal_volume_row(1, 1, 1)],
                base_ppi,
                end_ppi,
                QuantileConvention::Type7
            )
            .is_err()
        );
    }
}

#[test]
fn changed_sources_change_receipt_identity_even_when_ratio_and_answer_do_not() {
    let original = weighted_input(1, 1);
    let scaled = weighted_input(100, 1);
    let first = compute_kahn(&original).unwrap();
    let second = compute_kahn(&scaled).unwrap();
    assert_ne!(original.digest(), scaled.digest());
    assert_ne!(first.digest(), second.digest());
    assert_eq!(retained(&first), retained(&second));
    close(
        first.differential_pp().get(),
        second.differential_pp().get(),
        1e-11,
    );
}
