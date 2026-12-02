//! Arithmetic specification and synthetic boundary tests. These are not the
//! independent, sealed BD-061/BD-062 source captures or KA-RB-02 qualification.

use fpline_claim::filing_calculation::{Digest, hash};
use fpline_money::{BasisDefinition, BasisRow, Ccy, LiqBasis, MoneyError, Price, Unit};
use fpline_tariff::{
    CeilingCents, CeilingError, CeilingOperand, CeilingRules, NoticeMultiplier, SourceIdentity,
    ceiling::{CEILING_SCALE, NOTICE_SCALE, ROUNDING_ID, RULES_VERSION, next},
};
use fpline_units::{BasisId, KindAndBasis, Source};
use std::cmp::Ordering;

fn source(name: &str) -> SourceIdentity {
    SourceIdentity::new(name, hash(name.as_bytes())).unwrap()
}

fn basis_with(id: &str, unit: Unit, liquid: LiqBasis, citation: &str) -> BasisRow {
    BasisRow::new(
        BasisId::new(id).unwrap(), unit, BasisDefinition::Liquid(liquid),
        Source::new(citation, hash(citation.as_bytes())).unwrap(),
    ).unwrap()
}

fn basis() -> BasisRow {
    basis_with("BASE-BBL-60F-GSV", Unit::Barrel, LiqBasis::Gsv60F, "synthetic:barrel-basis")
}

fn price(ccy: Ccy, mantissa: i128, scale: u8, row: &BasisRow) -> Price {
    Price::new(ccy, mantissa, scale, KindAndBasis {
        kind: "liq_volume", basis: row.id().clone(),
    }).unwrap()
}

fn amount(mantissa: i128, scale: u8) -> CeilingCents {
    let row = basis();
    CeilingCents::from_price(price(Ccy::Usd, mantissa, scale, &row), row).unwrap()
}

fn prior(units: i128) -> CeilingOperand {
    CeilingOperand::new(amount(units, CEILING_SCALE), source("synthetic:prior-ceiling"))
}

fn notice(millionths: i128) -> NoticeMultiplier {
    NoticeMultiplier::from_decimal(millionths, NOTICE_SCALE, source("synthetic:notice")).unwrap()
}

#[test]
fn epping_values_are_a_specification_example_not_an_official_capture() {
    // BD-079's supplied values: 139.06 cents = USD 1.3906 per barrel.
    let result = next(&prior(13_906), &notice(1_019_976), &CeilingRules::v1()).unwrap();
    assert_eq!(result.single_value().unwrap().units(), 14_184);
    assert_eq!(result.single_value().unwrap().price().mantissa(), 14_184);
    assert_eq!(result.single_value().unwrap().price().scale(), 4);
    assert_eq!(result.rounding_witness().half_down.remainder, [786_256, 0, 0, 0]);
    assert_eq!(result.rounding_witness().half_down.denominator, [1_000_000, 0, 0, 0]);
    assert!(!result.rounding_tie());
    assert_eq!(result.prior().amount().units(), 13_906);
    assert_eq!(result.multiplier().mantissa(), 1_019_976);
    assert_eq!(result.prior().source().reference(), "synthetic:prior-ceiling");

    // Different notice years cannot be interchanged merely because both rise.
    let other_year = next(&prior(13_906), &notice(1_014_290), &CeilingRules::v1()).unwrap();
    assert_eq!(other_year.single_value().unwrap().units(), 14_105);
    assert_ne!(result.single_value(), other_year.single_value());
    // 32.00 cents is a separate filed-rate role, not the 139.06-cent ceiling.
    let wrong_seed = next(&prior(3_200), &notice(1_019_976), &CeilingRules::v1()).unwrap();
    assert_eq!(wrong_seed.single_value().unwrap().units(), 3_264);
    assert_ne!(result.single_value(), wrong_seed.single_value());
}

#[test]
fn spec_example_reproduction_window_does_not_fit_the_notice() {
    let rules = CeilingRules::v1();
    for millionths in 1_019_956..=1_020_027 {
        let result = next(&prior(13_906), &notice(millionths), &rules).unwrap();
        assert_eq!(result.single_value().unwrap().units(), 14_184, "notice {millionths}");
        assert_eq!(result.multiplier().mantissa(), millionths);
    }
    assert_eq!(next(&prior(13_906), &notice(1_019_955), &rules).unwrap().single_value().unwrap().units(), 14_183);
    assert_eq!(next(&prior(13_906), &notice(1_020_028), &rules).unwrap().single_value().unwrap().units(), 14_185);
}

#[test]
fn exact_half_retains_both_candidates_and_has_no_single_value() {
    let result = next(&prior(1), &notice(1_500_000), &CeilingRules::v1()).unwrap();
    assert!(result.rounding_tie());
    assert_eq!(result.lower().units(), 1);
    assert_eq!(result.upper().units(), 2);
    assert_eq!(result.single_value(), Err(CeilingError::RoundingTie));
    assert_eq!(result.rules().rounding_id(), ROUNDING_ID);
    let witness = result.rounding_witness();
    assert_eq!(witness.half_down.value, 1);
    assert_eq!(witness.half_up.value, 2);
    assert_eq!(witness.half_down.remainder, [500_000, 0, 0, 0]);
    assert_eq!(witness.half_down.denominator, [1_000_000, 0, 0, 0]);
    assert_eq!(witness.half_down.remainder, witness.half_up.remainder);
    assert_eq!(witness.half_down.denominator, witness.half_up.denominator);
    assert!(!witness.half_down.negative);
}

#[test]
fn nearest_non_ties_one_exact_digit_on_each_side() {
    for (millionths, expected) in [(1_499_999, 1), (1_500_001, 2)] {
        let result = next(&prior(1), &notice(millionths), &CeilingRules::v1()).unwrap();
        assert!(!result.rounding_tie());
        assert_eq!(result.single_value().unwrap().units(), expected);
        assert_eq!(result.lower(), result.upper());
    }
}

#[test]
fn exact_units_and_currency_minor_units_are_distinct() {
    assert_eq!(amount(1, 4).units(), 1); // USD 0.0001, not USD 0.01.
    assert_eq!(amount(1, 2).units(), 100);
    assert_eq!(amount(1, 0).units(), 10_000);
    assert_eq!(amount(10, 5).units(), 1);
    let row = basis();
    let error = CeilingCents::from_price(price(Ccy::Usd, 1, 5, &row), row).unwrap_err();
    assert_eq!(error, CeilingError::Arithmetic(MoneyError::PrecisionLoss));
}

#[test]
fn equivalent_decimal_expressions_preserve_amounts_and_original_scales() {
    let a = CeilingOperand::new(amount(13_900, 4), source("same:source"));
    let b = CeilingOperand::new(amount(139, 2), source("same:source"));
    let c = CeilingOperand::new(amount(139_000, 5), source("same:source"));
    let rules = CeilingRules::v1();
    let outcomes = [&a, &b, &c].map(|seed| next(seed, &notice(1_014_290), &rules).unwrap());
    assert_eq!(outcomes[0].lower(), outcomes[1].lower());
    assert_eq!(outcomes[1].lower(), outcomes[2].lower());
    assert_eq!(outcomes[0].rounding_witness(), outcomes[2].rounding_witness());
    assert_eq!(outcomes[0].prior().amount().price().scale(), 4);
    assert_eq!(outcomes[1].prior().amount().price().scale(), 2);
    assert_eq!(outcomes[2].prior().amount().price().scale(), 5);
    // Numerical invariance does not erase the exact source representation.
    assert_ne!(outcomes[0].fingerprint(), outcomes[1].fingerprint());
    assert_ne!(outcomes[1].fingerprint(), outcomes[2].fingerprint());
}

#[test]
fn a_published_multiplier_requires_exactly_six_declared_decimals() {
    assert!(NoticeMultiplier::from_decimal(101_429, 5, source("notice")).is_err());
    assert!(NoticeMultiplier::from_decimal(10_142_900, 7, source("notice")).is_err());
    assert!(NoticeMultiplier::from_decimal(101_429_045, 8, source("unrounded:reconstruction")).is_err());
    assert!(NoticeMultiplier::from_decimal(-1, 6, source("notice")).is_err());
    assert!(NoticeMultiplier::from_decimal(1_014_290, 6, source("notice")).is_ok());
}

#[test]
fn zero_values_remain_exact_without_legal_applicability_inference() {
    let rules = CeilingRules::v1();
    for (units, millionths) in [(0, 1_014_290), (25_000, 0), (0, 0)] {
        let result = next(&prior(units), &notice(millionths), &rules).unwrap();
        assert_eq!(result.single_value().unwrap().units(), 0);
        assert!(result.rounding_witness().half_down.is_exact());
    }
}

#[test]
fn currency_negative_and_unmatched_denominator_inputs_refuse() {
    let row = basis();
    let cad = CeilingCents::from_price(price(Ccy::Cad, 10_000, 4, &row), row.clone()).unwrap_err();
    assert_eq!(cad.refusal_code(), Some(182));
    assert!(CeilingCents::from_price(price(Ccy::Usd, -1, 4, &row), row.clone()).is_err());

    let cubic_metres = basis_with("BASE-M3-60F-GSV", Unit::CubicMetre, LiqBasis::Gsv60F, "synthetic:m3");
    assert_eq!(CeilingCents::from_price(price(Ccy::Usd, 1, 4, &cubic_metres), cubic_metres), Err(CeilingError::BasisMismatch));
    let other_name = basis_with("BASE-BBL-OTHER", Unit::Barrel, LiqBasis::Gsv60F, "synthetic:other");
    assert_eq!(CeilingCents::from_price(price(Ccy::Usd, 1, 4, &row), other_name), Err(CeilingError::BasisMismatch));
    let wrong_kind = Price::new(Ccy::Usd, 1, 4, KindAndBasis { kind: "energy", basis: row.id().clone() }).unwrap();
    assert_eq!(CeilingCents::from_price(wrong_kind, row), Err(CeilingError::BasisMismatch));
}

#[test]
fn full_liquid_basis_controls_comparability_and_identity() {
    let gross = basis();
    // Even the same name cannot collapse a different liquid construction.
    let net = basis_with(gross.id().as_str(), Unit::Barrel, LiqBasis::Nsv60F, "synthetic:barrel-basis");
    let a = CeilingCents::from_price(price(Ccy::Usd, 100, 4, &gross), gross).unwrap();
    let b = CeilingCents::from_price(price(Ccy::Usd, 100, 4, &net), net).unwrap();
    assert_eq!(a.checked_cmp(&b), Err(CeilingError::BasisMismatch));
    let result_a = next(&CeilingOperand::new(a, source("prior")), &notice(1_000_000), &CeilingRules::v1()).unwrap();
    let result_b = next(&CeilingOperand::new(b, source("prior")), &notice(1_000_000), &CeilingRules::v1()).unwrap();
    assert_eq!(result_a.lower().units(), result_b.lower().units());
    assert_ne!(result_a.fingerprint(), result_b.fingerprint());
}

#[test]
fn every_supported_liquid_basis_and_its_source_are_retained() {
    let mut fingerprints = std::collections::BTreeSet::new();
    for liquid in [LiqBasis::Gsv60F, LiqBasis::Nsv60F, LiqBasis::Gsv15C, LiqBasis::Nsv15C, LiqBasis::Observed] {
        let row = basis_with("BASE-BBL-DECLARED", Unit::Barrel, liquid, "synthetic:declared-basis");
        let seed = CeilingOperand::new(CeilingCents::from_price(price(Ccy::Usd, 100, 4, &row), row.clone()).unwrap(), source("prior"));
        let result = next(&seed, &notice(1_000_000), &CeilingRules::v1()).unwrap();
        assert_eq!(result.lower().basis(), &row);
        fingerprints.insert(result.fingerprint());
    }
    assert_eq!(fingerprints.len(), 5);
    let row = basis_with("BASE-BBL-60F-GSV", Unit::Barrel, LiqBasis::Gsv60F, "amended:basis-source");
    let alternate = CeilingOperand::new(CeilingCents::from_price(price(Ccy::Usd, 1, 4, &row), row).unwrap(), source("synthetic:prior-ceiling"));
    let rules = CeilingRules::v1();
    assert_ne!(next(&prior(1), &notice(1_000_000), &rules).unwrap().fingerprint(), next(&alternate, &notice(1_000_000), &rules).unwrap().fingerprint());
}

#[test]
fn compared_amounts_require_the_same_basis_and_use_exact_units() {
    assert_eq!(amount(100, 4).checked_cmp(&amount(1, 2)), Ok(Ordering::Equal));
    assert_eq!(amount(99, 4).checked_cmp(&amount(1, 2)), Ok(Ordering::Less));
    assert_eq!(amount(101, 4).checked_cmp(&amount(1, 2)), Ok(Ordering::Greater));
}

#[test]
fn large_exact_intermediates_do_not_overflow_a_representable_result() {
    // MAX * 1_000_000 cannot fit i128; its final ceiling can.
    let result = next(&prior(i128::MAX), &notice(1_000_000), &CeilingRules::v1()).unwrap();
    assert_eq!(result.single_value().unwrap().units(), i128::MAX);
    assert!(result.rounding_witness().half_down.is_exact());
    let half = next(&prior(i128::MAX), &notice(500_000), &CeilingRules::v1()).unwrap();
    assert!(half.rounding_tie());
    assert_eq!(half.lower().units(), i128::MAX / 2);
    assert_eq!(half.upper().units(), i128::MAX / 2 + 1);
}

#[test]
fn genuine_final_overflow_and_overscaled_input_refuse() {
    let error = next(&prior(i128::MAX), &notice(2_000_000), &CeilingRules::v1()).unwrap_err();
    assert_eq!(error, CeilingError::Arithmetic(MoneyError::Overflow));
    let row = basis();
    let error = CeilingCents::from_price(price(Ccy::Usd, i128::MAX, 0, &row), row).unwrap_err();
    assert_eq!(error, CeilingError::Arithmetic(MoneyError::Overflow));
}

#[test]
fn bounded_grid_matches_an_independent_integer_oracle() {
    let rules = CeilingRules::v1();
    let multipliers = [0, 1, 499_999, 500_000, 500_001, 999_999, 1_000_000, 1_014_290, 1_019_976, 1_500_000, 2_000_001];
    for units in 0..=128 {
        for millionths in multipliers {
            // This deliberately small reference uses plain integer quotient
            // and remainder; it does not call the candidate rounding helper.
            let exact = units * millionths;
            let floor = exact / 1_000_000;
            let twice_remainder = 2 * (exact % 1_000_000);
            let lower = floor + i128::from(twice_remainder > 1_000_000);
            let upper = floor + i128::from(twice_remainder >= 1_000_000);
            let result = next(&prior(units), &notice(millionths), &rules).unwrap();
            assert_eq!((result.lower().units(), result.upper().units()), (lower, upper), "prior={units}; notice={millionths}");
            assert_eq!(result.rounding_tie(), twice_remainder == 1_000_000);
            for candidate in [result.lower(), result.upper()] {
                assert!((candidate.units() * 1_000_000 - exact).abs() <= 500_000);
            }
        }
    }
}

#[test]
fn both_ceiling_bounds_are_monotone_in_the_notice() {
    let rules = CeilingRules::v1();
    for units in [0, 1, 3, 10_000, 13_906, 1_000_000] {
        let mut previous = (0, 0);
        for millionths in (0..=2_000_000).step_by(7_919) {
            let result = next(&prior(units), &notice(millionths), &rules).unwrap();
            assert!(result.lower().units() >= previous.0);
            assert!(result.upper().units() >= previous.1);
            previous = (result.lower().units(), result.upper().units());
        }
    }
}

#[test]
fn chained_years_round_each_year_instead_of_combining_multipliers() {
    let rules = CeilingRules::v1();
    let first = next(&prior(1), &notice(1_400_000), &rules).unwrap();
    let next_seed = CeilingOperand::new(first.single_value().unwrap().clone(), SourceIdentity::new("synthetic:year-one-receipt", first.fingerprint()).unwrap());
    let second = next(&next_seed, &notice(1_400_000), &rules).unwrap();
    let combined = next(&prior(1), &notice(1_960_000), &rules).unwrap();
    assert_eq!(first.single_value().unwrap().units(), 1);
    assert_eq!(second.single_value().unwrap().units(), 1);
    assert_eq!(combined.single_value().unwrap().units(), 2);
    assert_eq!(second.prior().source().digest(), first.fingerprint());
}

#[test]
fn reruns_and_batch_order_preserve_each_receipt() {
    let rules = CeilingRules::v1();
    let inputs = [1, 2, 13_906, 99_999];
    let forward: std::collections::BTreeMap<_, _> = inputs.into_iter().map(|units| {
        (units, next(&prior(units), &notice(1_014_290), &rules).unwrap().canonical_bytes())
    }).collect();
    let reverse: std::collections::BTreeMap<_, _> = inputs.into_iter().rev().map(|units| {
        let a = next(&prior(units), &notice(1_014_290), &rules).unwrap();
        let b = next(&prior(units), &notice(1_014_290), &rules).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.fingerprint(), hash(&a.canonical_bytes()));
        (units, a.canonical_bytes())
    }).collect();
    assert_eq!(forward, reverse);
}

#[test]
fn all_source_identities_participate_in_the_receipt() {
    let rules = CeilingRules::v1();
    let baseline = next(&prior(100), &notice(1_000_000), &rules).unwrap();
    let seed_changed = CeilingOperand::new(amount(100, 4), source("different:prior-source"));
    let changed = next(&seed_changed, &notice(1_000_000), &rules).unwrap();
    assert_eq!(baseline.single_value(), changed.single_value());
    assert_ne!(baseline.fingerprint(), changed.fingerprint());
    let notice_changed = NoticeMultiplier::from_decimal(1_000_000, 6, source("different:notice-source")).unwrap();
    assert_ne!(baseline.fingerprint(), next(&prior(100), &notice_changed, &rules).unwrap().fingerprint());
    let digest_changed = NoticeMultiplier::from_decimal(1_000_000, 6, SourceIdentity::new("synthetic:notice", hash(b"changed receipt")).unwrap()).unwrap();
    assert_ne!(baseline.fingerprint(), next(&prior(100), &digest_changed, &rules).unwrap().fingerprint());
}

#[test]
fn rules_identity_is_implemented_source_not_a_caller_supplied_hash() {
    let rules = CeilingRules::new(RULES_VERSION, ROUNDING_ID).unwrap();
    assert_eq!(rules, CeilingRules::v1());
    assert_eq!(rules.fn_digest(), hash(include_bytes!("../src/ceiling.rs")));
    assert!(CeilingRules::new("unknown", ROUNDING_ID).is_err());
    assert!(CeilingRules::new(RULES_VERSION, "truncate").is_err());
    assert!(CeilingRules::new("", "").is_err());
    let output = next(&prior(1), &notice(1_000_000), &rules).unwrap();
    assert_eq!(output.rules().rules_version(), RULES_VERSION);
    assert_eq!(output.rules().rounding_id(), ROUNDING_ID);
    assert_eq!(output.rules().fn_digest(), rules.fn_digest());
}

#[test]
fn missing_zero_or_unbounded_source_identity_refuses() {
    assert!(SourceIdentity::new("", hash(b"nonzero")).is_err());
    assert!(SourceIdentity::new(" \t", hash(b"nonzero")).is_err());
    assert!(SourceIdentity::new("source\nsecond", hash(b"nonzero")).is_err());
    assert!(SourceIdentity::new("x".repeat(4097), hash(b"nonzero")).is_err());
    assert!(SourceIdentity::new("source", Digest::from_bytes([0; 32])).is_err());
    assert!(SourceIdentity::new("x".repeat(4096), hash(b"nonzero")).is_ok());
    let row = BasisRow::new(BasisId::new("BASE-BBL-60F-GSV").unwrap(), Unit::Barrel,
        BasisDefinition::Liquid(LiqBasis::Gsv60F), Source::new("source", Digest::from_bytes([0; 32])).unwrap()).unwrap();
    assert!(CeilingCents::from_price(price(Ccy::Usd, 1, 4, &row), row).is_err());
}
