//! Synthetic arithmetic regressions at the ceiling representation limits.
//! These do not qualify a notice, movement, or official source capture.

use fpline_claim::filing_calculation::hash;
use fpline_money::{BasisDefinition, BasisRow, Ccy, LiqBasis, MoneyError, Price, Unit};
use fpline_tariff::{
    CeilingCents, CeilingError, CeilingOperand, CeilingRules, NoticeMultiplier, SourceIdentity,
    ceiling::{CEILING_SCALE, NOTICE_SCALE, next},
};
use fpline_units::{BasisId, KindAndBasis, Source};

fn source(reference: &str) -> SourceIdentity {
    SourceIdentity::new(reference, hash(reference.as_bytes())).unwrap()
}

fn prior_at_scale(mantissa: i128, scale: u8) -> Result<CeilingOperand, CeilingError> {
    let basis = BasisRow::new(
        BasisId::new("BASE-BBL-60F-GSV").unwrap(),
        Unit::Barrel,
        BasisDefinition::Liquid(LiqBasis::Gsv60F),
        Source::new("synthetic:barrel-basis", hash(b"synthetic:barrel-basis")).unwrap(),
    )
    .unwrap();
    let price = Price::new(
        Ccy::Usd,
        mantissa,
        scale,
        KindAndBasis {
            kind: "liq_volume",
            basis: basis.id().clone(),
        },
    )?;
    Ok(CeilingOperand::new(
        CeilingCents::from_price(price, basis)?,
        source("synthetic:prior-ceiling"),
    ))
}

fn prior(units: i128) -> CeilingOperand {
    prior_at_scale(units, CEILING_SCALE).unwrap()
}

fn notice(millionths: i128) -> NoticeMultiplier {
    NoticeMultiplier::from_decimal(millionths, NOTICE_SCALE, source("synthetic:notice")).unwrap()
}

#[test]
fn wide_non_half_product_preserves_the_exact_rounding_remainder() {
    // Integer division of MAX * 999_999 by 1_000_000 gives this quotient
    // and remainder 894_273. The 45-digit numerator cannot fit in i128.
    const TRUNCATED: i128 = 170_141_013_319_285_771_262_455_572_028_580_389_842;
    let result = next(&prior(i128::MAX), &notice(999_999), &CeilingRules::v1()).unwrap();

    assert_eq!(result.single_value().unwrap().units(), TRUNCATED + 1);
    assert!(!result.rounding_tie());
    assert_eq!(result.lower(), result.upper());
    for witness in [
        result.rounding_witness().half_down,
        result.rounding_witness().half_up,
    ] {
        assert_eq!(witness.value, TRUNCATED + 1);
        assert_eq!(witness.remainder, [894_273, 0, 0, 0]);
        assert_eq!(witness.denominator, [1_000_000, 0, 0, 0]);
        assert!(!witness.is_exact());
        assert!(!witness.negative);
    }
}

#[test]
fn overflowing_upper_half_candidate_cannot_be_discarded() {
    // This seed is (2^128 - 1) / 3. Multiplication by 1.5 produces
    // MAX + 1/2: the lower candidate fits, but the upper one does not.
    const SEED: i128 = 113_427_455_640_312_821_154_458_202_477_256_070_485;
    let rules = CeilingRules::v1();
    let multiplier = notice(1_500_000);
    let neighbor = next(&prior(SEED - 1), &multiplier, &rules).unwrap();
    assert_eq!(neighbor.single_value().unwrap().units(), i128::MAX - 1);
    assert!(neighbor.rounding_witness().half_down.is_exact());

    assert_eq!(
        next(&prior(SEED), &multiplier, &rules).unwrap_err(),
        CeilingError::Arithmetic(MoneyError::Overflow),
    );
}

#[test]
fn rounding_increment_overflow_refuses_even_when_the_truncated_value_fits() {
    // This seed is (2^129 - 1) / 7. Multiplication by 1.75 produces
    // MAX + 3/4: division fits, but both nearest-rounding rules overflow.
    const SEED: i128 = 97_223_533_405_982_418_132_392_744_980_505_203_273;
    let rules = CeilingRules::v1();
    let multiplier = notice(1_750_000);
    let neighbor = next(&prior(SEED - 1), &multiplier, &rules).unwrap();
    assert_eq!(neighbor.single_value().unwrap().units(), i128::MAX - 1);
    assert!(neighbor.rounding_witness().half_up.is_exact());

    assert_eq!(
        next(&prior(SEED), &multiplier, &rules).unwrap_err(),
        CeilingError::Arithmetic(MoneyError::Overflow),
    );
}

#[test]
fn maximum_source_scale_is_exact_and_does_not_hide_subgrid_residue() {
    let rules = CeilingRules::v1();
    let multiplier = notice(1_019_976);
    let mantissa = 13_906_i128 * 10_i128.pow(34);
    let scaled = prior_at_scale(mantissa, 38).unwrap();
    let result = next(&scaled, &multiplier, &rules).unwrap();
    let ordinary = next(&prior(13_906), &multiplier, &rules).unwrap();

    assert_eq!(scaled.amount().units(), 13_906);
    assert_eq!(result.single_value(), ordinary.single_value());
    assert_eq!(result.single_value().unwrap().units(), 14_184);
    assert_eq!(result.rounding_witness(), ordinary.rounding_witness());
    assert_eq!(result.prior().amount().price().mantissa(), mantissa);
    assert_eq!(result.prior().amount().price().scale(), 38);
    assert_ne!(result.fingerprint(), ordinary.fingerprint());

    // Neither one source atom above nor below an exact grid value may be
    // silently rounded away while constructing the prior-ceiling operand.
    for residue in [-1, 1] {
        assert_eq!(
            prior_at_scale(mantissa + residue, 38).unwrap_err(),
            CeilingError::Arithmetic(MoneyError::PrecisionLoss),
        );
    }
}
