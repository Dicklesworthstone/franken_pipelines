use fpline_units::*;
mod support;
use support::*;
fn expect_oracle(name: &str, actual: Rational) {
    let oracle = oracles::oracle(name);
    assert_eq!(actual, oracle.exact, "{name}");
    assert_eq!(
        actual
            .round_scaled(oracle.scale, RoundingMode::HalfEven)
            .unwrap()
            .value,
        oracle.mantissa,
        "{name}"
    );
}

#[test]
fn one_changed_oracle_value_changes_the_expected_result() {
    let expected = oracles::oracle("KA-SUB-03");
    let actual = constants::btu_it_joules()
        .checked_mul(Rational::from_integer(1_000_000))
        .unwrap()
        .checked_div(Rational::from_integer(1_000_000_000))
        .unwrap();
    expect_oracle("KA-SUB-03", actual);

    let source = std::str::from_utf8(oracles::BYTES).unwrap();
    let mantissa = format!("\"mantissa\":\"{}\"", expected.mantissa);
    assert_eq!(source.matches(&mantissa).count(), 1);
    let wrong = expected.mantissa + 1;
    let mutated = source.replacen(&mantissa, &format!("\"mantissa\":\"{wrong}\""), 1);
    assert!(oracles::check_pin(mutated.as_bytes()).is_err());
    let cases = oracles::parse(mutated.as_bytes()).unwrap();
    let changed = &cases["KA-SUB-03"];
    assert_eq!(changed.mantissa, wrong);
    assert_eq!(changed.exact, expected.exact);
    assert_ne!(
        actual
            .round_scaled(changed.scale, RoundingMode::HalfEven)
            .unwrap()
            .value,
        changed.mantissa,
        "a changed JSON value must fail the arithmetic comparison even if the digest check is bypassed",
    );
}

#[test]
fn exact_constants_match_independent_oracles() {
    expect_oracle(
        "PSI-EXACT",
        constants::pound_kilograms()
            .checked_mul(constants::standard_gravity())
            .unwrap()
            .checked_div(
                constants::inch_metres()
                    .checked_mul(constants::inch_metres())
                    .unwrap(),
            )
            .unwrap(),
    );
    expect_oracle("PSI-EXACT", constants::psi_pascals());
    expect_oracle(
        "KA-SUB-02",
        PressureAbs::new(constants::atmosphere_pascals(), PressureUnit::Pascal)
            .unwrap()
            .in_unit(PressureUnit::Psi)
            .unwrap(),
    );
    let inch = constants::inch_metres();
    let barrel = Rational::from_integer(42 * 231)
        .checked_mul(inch)
        .unwrap()
        .checked_mul(inch)
        .unwrap()
        .checked_mul(inch)
        .unwrap();
    expect_oracle("KA-SUB-05", barrel);
    expect_oracle("KA-SUB-05", constants::barrel_cubic_metres());
    expect_oracle(
        "KA-SUB-03",
        constants::btu_it_joules()
            .checked_mul(Rational::from_integer(1_000_000))
            .unwrap()
            .checked_div(Rational::from_integer(1_000_000_000))
            .unwrap(),
    );
    let foot = constants::foot_metres();
    assert_eq!(
        constants::mcf_cubic_metres(),
        foot.checked_mul(foot)
            .unwrap()
            .checked_mul(foot)
            .unwrap()
            .checked_mul(Rational::from_integer(1000))
            .unwrap()
    );
    assert_eq!(
        constants::gallon_cubic_metres()
            .checked_mul(Rational::from_integer(42))
            .unwrap(),
        barrel
    );
}

#[test]
fn affine_temperatures_and_gauge_pressure_are_distinct() {
    expect_oracle(
        "TEMP-ABS-32F",
        TempAbs::fahrenheit(Rational::from_integer(32))
            .unwrap()
            .as_kelvin(),
    );
    expect_oracle(
        "TEMP-ABS-60F",
        TempAbs::fahrenheit(Rational::from_integer(60))
            .unwrap()
            .as_kelvin(),
    );
    expect_oracle(
        "TEMP-DELTA-1F",
        TempDelta::fahrenheit(Rational::ONE).unwrap().as_kelvin(),
    );
    assert!(TempAbs::kelvin(Rational::ZERO).is_err());
    assert!(PressureAbs::new(Rational::from_integer(-1), PressureUnit::Psi).is_err());
    let m = meter();
    let p = period();
    assert_eq!(
        gauge_to_absolute(Rational::from_integer(500), PressureUnit::Psi, &m, p, None)
            .unwrap_err()
            .code(),
        Some("FPLINE-REF-183")
    );
    let claim = AtmosphericClaim {
        id: ClaimId::parse("clm_atmosphere").unwrap(),
        meter: m.clone(),
        period: p,
        pressure: PressureAbs::new(Rational::new(1837, 125).unwrap(), PressureUnit::Psi).unwrap(),
        source: source(),
    };
    expect_oracle(
        "GAUGE-WITH-ATM",
        gauge_to_absolute(
            Rational::from_integer(500),
            PressureUnit::Psi,
            &m,
            p,
            Some(&claim),
        )
        .unwrap()
        .in_unit(PressureUnit::Psi)
        .unwrap(),
    );
    assert!(
        gauge_to_absolute(
            Rational::from_integer(500),
            PressureUnit::Psi,
            &m,
            Period::new(1, 86401).unwrap(),
            Some(&claim)
        )
        .is_err()
    );
}

#[test]
fn all_rounding_laws_have_explicit_signed_ties() {
    let modes = [
        (RoundingMode::HalfUp, 3, -2),
        (RoundingMode::HalfDown, 2, -3),
        (RoundingMode::HalfEven, 2, -2),
        (RoundingMode::HalfAwayFromZero, 3, -3),
        (RoundingMode::HalfTowardZero, 2, -2),
        (RoundingMode::Ceiling, 3, -2),
        (RoundingMode::Floor, 2, -3),
        (RoundingMode::TowardZero, 2, -2),
        (RoundingMode::AwayFromZero, 3, -3),
    ];
    for (mode, positive, negative) in modes {
        assert_eq!(
            Rational::new(5, 2).unwrap().round(mode).unwrap().value,
            positive
        );
        assert_eq!(
            Rational::new(-5, 2).unwrap().round(mode).unwrap().value,
            negative
        );
        assert_eq!(
            round_integer_product(5, Rational::new(1, 2).unwrap(), 0, mode)
                .unwrap()
                .value,
            positive
        );
        assert_eq!(
            round_decimal_product(-25, 1, 1, 0, 0, mode).unwrap().value,
            negative
        );
    }
    assert_eq!(
        Rational::new(7, 2)
            .unwrap()
            .round(RoundingMode::HalfEven)
            .unwrap()
            .value,
        4
    );
    assert_eq!(
        Rational::new(-7, 2)
            .unwrap()
            .round(RoundingMode::HalfEven)
            .unwrap()
            .value,
        -4
    );
    assert_eq!(
        Rational::new(1, 3).unwrap().round(RoundingMode::Exact),
        Err(UnitError::PrecisionLoss)
    );
}

#[test]
fn full_range_scaled_rounding_and_cross_cancellation() {
    assert_eq!(
        Rational::new(i128::MAX, 11)
            .unwrap()
            .round_scaled(1, RoundingMode::HalfEven)
            .unwrap()
            .value,
        154673803145881119756079367014440096115
    );
    let almost_half = Rational::new(
        170141183460469231731687303715884105726,
        340282366920938463463374607431768211453,
    )
    .unwrap();
    let rounded = almost_half.round_scaled(1, RoundingMode::HalfEven).unwrap();
    assert_eq!(rounded.value, 5);
    assert_eq!(rounded.remainder, 340282366920938463463374607431768211448);
    assert!(!rounded.negative);
    assert_eq!(
        almost_half
            .checked_neg()
            .unwrap()
            .round_scaled(1, RoundingMode::HalfEven)
            .unwrap()
            .value,
        -5
    );
    let k = i128::MAX / 4;
    assert_eq!(
        Rational::new(3 * k + 1, 3)
            .unwrap()
            .checked_sub(Rational::new(4 * k + 1, 4).unwrap())
            .unwrap(),
        Rational::new(1, 12).unwrap()
    );
    assert_eq!(
        Rational::from_integer(-1)
            .checked_sub(Rational::from_integer(i128::MIN))
            .unwrap(),
        Rational::from_integer(i128::MAX)
    );
    assert_eq!(
        Rational::from_integer(i128::MIN)
            .round(RoundingMode::Exact)
            .unwrap()
            .value,
        i128::MIN
    );
    assert_eq!(
        Rational::from_integer(i128::MAX).round_scaled(1, RoundingMode::HalfEven),
        Err(UnitError::Overflow)
    );
    assert_eq!(
        Rational::from_integer(i128::MIN).checked_div(Rational::from_integer(-1)),
        Err(UnitError::Overflow)
    );
}

#[test]
fn decimal_product_rounds_only_once_and_retains_exact_witness() {
    let result = round_decimal_product(12345, 5, 1_000_000, 3, 2, RoundingMode::HalfEven).unwrap();
    assert_eq!(result.value, 12345);
    assert!(result.is_exact());
    let result = round_decimal_product(125, 3, 1, 0, 2, RoundingMode::HalfEven).unwrap();
    assert_eq!(result.value, 12);
    assert!(!result.is_exact());
    assert_eq!(result.remainder, [5, 0, 0, 0]);
    assert_eq!(result.denominator, [10, 0, 0, 0]);
    // Wide numerator and denominator are both required, but the final amount is ordinary.
    let result = round_decimal_product(
        i128::MAX,
        38,
        1_000_000_000_000_000_000,
        18,
        2,
        RoundingMode::HalfEven,
    )
    .unwrap();
    assert_eq!(result.value, 170);
    assert_eq!(
        round_decimal_product(i128::MAX, 0, 2, 0, 0, RoundingMode::HalfEven),
        Err(UnitError::Overflow)
    );
    assert!(round_decimal_product(1, 39, 1, 0, 0, RoundingMode::HalfEven).is_err());
}

#[test]
fn exact_quantity_addition_checks_every_intermediate() {
    let a = qty::<EnergyKind>(i128::MAX, 3, "BTU-IT");
    let one = qty::<EnergyKind>(1, 3, "BTU-IT");
    assert_eq!(a.checked_add(&one), Err(UnitError::Overflow));
    assert_eq!(a.checked_add(&one.checked_sub(&one).unwrap()).unwrap(), a);
    for n in -100..100 {
        let a = qty::<EnergyKind>(n, 2, "BTU-IT");
        let b = qty::<EnergyKind>(3 * n, 3, "BTU-IT");
        let c = qty::<EnergyKind>(7 - n, 1, "BTU-IT");
        assert_eq!(a.checked_add(&b).unwrap(), b.checked_add(&a).unwrap());
        assert_eq!(
            a.checked_add(&b).unwrap().checked_add(&c).unwrap(),
            a.checked_add(&b.checked_add(&c).unwrap()).unwrap()
        );
    }
}
