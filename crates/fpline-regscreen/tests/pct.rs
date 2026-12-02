use fpline_money::{Ccy, Money, MoneyPrecision, Price};
use fpline_regscreen::pct::{
    DISPLAY_SCALE, PctDisposition, PctError, PctInputs, PctRole, PctUndecidableReason,
    THRESHOLD_PERCENTAGE_POINTS, evaluate,
};
use fpline_units::{
    BasisId, Digest, KindAndBasis, Rational, RoundingMode, RoundingRule, RuleId, Source, UnitError,
};

fn per(kind: &'static str, basis: &str) -> KindAndBasis {
    KindAndBasis {
        kind,
        basis: BasisId::parse(basis).unwrap(),
    }
}

fn price(mantissa: i128, scale: u8) -> Price {
    Price::new(
        Ccy::Usd,
        mantissa,
        scale,
        per("liq_volume", "BASE-BBL-FIXTURE"),
    )
    .unwrap()
}

fn money(minor: i128) -> Money {
    Money::new(Ccy::Usd, minor)
}

fn inputs(prior: Price, proposed: Price, earlier: i128, later: i128) -> PctInputs {
    PctInputs {
        prior_filed_rate: Some(prior),
        proposed_rate: Some(proposed),
        earlier_filed_cos: Some(money(earlier)),
        later_filed_cos: Some(money(later)),
    }
}

fn rule(mode: RoundingMode) -> RoundingRule {
    RoundingRule::new(
        RuleId::parse("ROUND-PCT-DISPLAY-FIXTURE").unwrap(),
        mode,
        Source::new(
            "fixture:BD-079-PCT-display-rule",
            Digest::from_bytes([37; 32]),
        )
        .unwrap(),
    )
    .unwrap()
}

fn rational(numerator: i128, denominator: u128) -> Rational {
    Rational::new(numerator, denominator).unwrap()
}

#[test]
fn threshold_is_signed_and_exact_before_identical_six_place_displays() {
    // The rates yield 9.9999996, 10, and 10.0000004 percentage points.
    // These independent decimal answers all display as 10.000000.
    let display_rule = rule(RoundingMode::HalfEven);
    for (proposed, expected, disposition) in [
        (
            1_099_999_996,
            rational(24_999_999, 2_500_000),
            PctDisposition::BelowThreshold,
        ),
        (1_100_000_000, rational(10, 1), PctDisposition::Undecidable),
        (
            1_100_000_004,
            rational(25_000_001, 2_500_000),
            PctDisposition::AboveThreshold,
        ),
    ] {
        let report = evaluate(inputs(price(1, 0), price(proposed, 9), 100, 100)).unwrap();
        assert_eq!(report.rate_change_percent(), Some(expected));
        assert_eq!(report.cos_change_percent(), Some(Rational::ZERO));
        assert_eq!(report.gap_percentage_points(), Some(expected));
        assert_eq!(report.disposition(), disposition);
        let display = report.display(&display_rule).unwrap();
        assert_eq!(
            display.gap_percentage_points().unwrap().to_string(),
            "10.000000"
        );
        assert_eq!(
            display.gap_percentage_points().unwrap().scale(),
            DISPLAY_SCALE
        );
        assert_eq!(display.rule(), &display_rule);
        if disposition == PctDisposition::Undecidable {
            assert_eq!(report.reasons(), &[PctUndecidableReason::ExactThresholdTie]);
        } else {
            assert!(report.reasons().is_empty());
        }
    }
    assert_eq!(THRESHOLD_PERCENTAGE_POINTS, 10);
}

#[test]
fn negative_gap_is_below_threshold_without_an_absolute_value() {
    let original = inputs(price(100, 2), price(110, 2), 100, 150);
    let report = evaluate(original.clone()).unwrap();
    assert_eq!(report.inputs(), &original);
    assert_eq!(report.rate_change_percent(), Some(rational(10, 1)));
    assert_eq!(report.cos_change_percent(), Some(rational(50, 1)));
    assert_eq!(report.gap_percentage_points(), Some(rational(-40, 1)));
    assert_eq!(report.disposition(), PctDisposition::BelowThreshold);
    let display = report.display(&rule(RoundingMode::HalfEven)).unwrap();
    assert_eq!(
        display.rate_change_percent().unwrap().to_string(),
        "10.000000"
    );
    assert_eq!(
        display.cos_change_percent().unwrap().to_string(),
        "50.000000"
    );
    assert_eq!(
        display.gap_percentage_points().unwrap().to_string(),
        "-40.000000"
    );
}

#[test]
fn signed_cost_changes_do_not_require_revenue_or_cost_recovery() {
    // Only the filed rate and the two filed COS values enter the PCT. A separate
    // under-recovery or docket finding cannot suppress this signed comparison.
    let report = evaluate(inputs(price(100, 2), price(110, 2), 300, 250)).unwrap();
    assert_eq!(report.cos_change_percent(), Some(rational(-50, 3)));
    assert_eq!(report.gap_percentage_points(), Some(rational(80, 3)));
    assert_eq!(report.disposition(), PctDisposition::AboveThreshold);

    let signed = evaluate(inputs(price(100, 2), price(110, 2), -100, 100)).unwrap();
    assert_eq!(signed.cos_change_percent(), Some(rational(-200, 1)));
    assert_eq!(signed.gap_percentage_points(), Some(rational(210, 1)));
    assert_eq!(signed.disposition(), PctDisposition::AboveThreshold);
    let both_negative = evaluate(inputs(price(100, 2), price(110, 2), -100, -150)).unwrap();
    assert_eq!(both_negative.cos_change_percent(), Some(rational(50, 1)));
    assert_eq!(
        both_negative.gap_percentage_points(),
        Some(rational(-40, 1))
    );
}

#[test]
fn each_missing_input_is_undecidable_and_independent_changes_survive() {
    for role in [
        PctRole::PriorFiledRate,
        PctRole::ProposedRate,
        PctRole::EarlierFiledCos,
        PctRole::LaterFiledCos,
    ] {
        let mut supplied = inputs(price(100, 2), price(125, 2), 100, 150);
        match role {
            PctRole::PriorFiledRate => supplied.prior_filed_rate = None,
            PctRole::ProposedRate => supplied.proposed_rate = None,
            PctRole::EarlierFiledCos => supplied.earlier_filed_cos = None,
            PctRole::LaterFiledCos => supplied.later_filed_cos = None,
        }
        let report = evaluate(supplied.clone()).unwrap();
        assert_eq!(report.inputs(), &supplied);
        assert_eq!(report.disposition(), PctDisposition::Undecidable);
        assert_eq!(
            report.reasons(),
            &[PctUndecidableReason::MissingInput(role)]
        );
        assert_eq!(report.gap_percentage_points(), None);
        let display = report.display(&rule(RoundingMode::HalfEven)).unwrap();
        assert_eq!(display.gap_percentage_points(), None);
        match role {
            PctRole::PriorFiledRate | PctRole::ProposedRate => {
                assert_eq!(report.rate_change_percent(), None);
                assert_eq!(report.cos_change_percent(), Some(rational(50, 1)));
                assert_eq!(display.rate_change_percent(), None);
            }
            PctRole::EarlierFiledCos | PctRole::LaterFiledCos => {
                assert_eq!(report.rate_change_percent(), Some(rational(25, 1)));
                assert_eq!(report.cos_change_percent(), None);
                assert_eq!(display.cos_change_percent(), None);
            }
        }
    }
}

#[test]
fn all_missing_and_zero_denominators_retain_every_reason_in_role_order() {
    let missing = evaluate(PctInputs {
        prior_filed_rate: None,
        proposed_rate: None,
        earlier_filed_cos: None,
        later_filed_cos: None,
    })
    .unwrap();
    assert_eq!(missing.disposition(), PctDisposition::Undecidable);
    assert_eq!(
        missing.reasons(),
        &[
            PctUndecidableReason::MissingInput(PctRole::PriorFiledRate),
            PctUndecidableReason::MissingInput(PctRole::ProposedRate),
            PctUndecidableReason::MissingInput(PctRole::EarlierFiledCos),
            PctUndecidableReason::MissingInput(PctRole::LaterFiledCos),
        ]
    );
    let zero = evaluate(inputs(price(0, 2), price(100, 2), 0, 100)).unwrap();
    assert_eq!(zero.disposition(), PctDisposition::Undecidable);
    assert_eq!(zero.rate_change_percent(), None);
    assert_eq!(zero.cos_change_percent(), None);
    assert_eq!(zero.gap_percentage_points(), None);
    assert_eq!(
        zero.reasons(),
        &[
            PctUndecidableReason::ZeroDenominator(PctRole::PriorFiledRate),
            PctUndecidableReason::ZeroDenominator(PctRole::EarlierFiledCos),
        ]
    );
    let mixed = evaluate(PctInputs {
        prior_filed_rate: Some(price(0, 2)),
        proposed_rate: None,
        earlier_filed_cos: None,
        later_filed_cos: Some(money(0)),
    })
    .unwrap();
    assert_eq!(
        mixed.reasons(),
        &[
            PctUndecidableReason::ZeroDenominator(PctRole::PriorFiledRate),
            PctUndecidableReason::MissingInput(PctRole::ProposedRate),
            PctUndecidableReason::MissingInput(PctRole::EarlierFiledCos),
        ]
    );
}

#[test]
fn genuine_zero_numerators_are_valid_and_are_not_missing_data() {
    let report = evaluate(inputs(price(1, 0), price(0, 0), 100, 0)).unwrap();
    assert_eq!(report.rate_change_percent(), Some(rational(-100, 1)));
    assert_eq!(report.cos_change_percent(), Some(rational(-100, 1)));
    assert_eq!(report.gap_percentage_points(), Some(Rational::ZERO));
    assert_eq!(report.disposition(), PctDisposition::BelowThreshold);
    assert!(report.reasons().is_empty());
}

#[test]
fn every_operand_must_be_usd_even_if_other_operands_are_missing() {
    for role in [
        PctRole::PriorFiledRate,
        PctRole::ProposedRate,
        PctRole::EarlierFiledCos,
        PctRole::LaterFiledCos,
    ] {
        let mut supplied = inputs(price(100, 2), price(110, 2), 100, 100);
        let cad_price =
            Price::new(Ccy::Cad, 100, 2, per("liq_volume", "BASE-BBL-FIXTURE")).unwrap();
        match role {
            PctRole::PriorFiledRate => supplied.prior_filed_rate = Some(cad_price),
            PctRole::ProposedRate => supplied.proposed_rate = Some(cad_price),
            PctRole::EarlierFiledCos => {
                supplied.earlier_filed_cos = Some(Money::new(Ccy::Cad, 100))
            }
            PctRole::LaterFiledCos => supplied.later_filed_cos = Some(Money::new(Ccy::Cad, 100)),
        }
        assert_eq!(
            evaluate(supplied.clone()),
            Err(PctError::CurrencyMismatch(role))
        );
        match role {
            PctRole::PriorFiledRate | PctRole::ProposedRate => supplied.earlier_filed_cos = None,
            PctRole::EarlierFiledCos | PctRole::LaterFiledCos => supplied.prior_filed_rate = None,
        }
        assert_eq!(evaluate(supplied), Err(PctError::CurrencyMismatch(role)));
    }
}

#[test]
fn price_denominator_kind_and_basis_must_both_match_exactly() {
    for denominator in [
        per("energy", "BASE-BBL-FIXTURE"),
        per("liq_volume", "BASE-OTHER-BBL-BASIS"),
    ] {
        let proposed = Price::new(Ccy::Usd, 110, 2, denominator).unwrap();
        let mut supplied = inputs(price(100, 2), proposed, 100, 100);
        assert_eq!(
            evaluate(supplied.clone()),
            Err(PctError::PriceDenominatorMismatch)
        );
        supplied.later_filed_cos = None;
        assert_eq!(evaluate(supplied), Err(PctError::PriceDenominatorMismatch));
    }
}

#[test]
fn exact_decimal_reexpression_preserves_decision_and_original_precision() {
    for scale in 2_u8..=38 {
        let factor = 10_i128.pow(u32::from(scale - 2));
        let precision = MoneyPrecision {
            scale,
            source_scale: scale,
            reporting_scale: 38 - scale,
        };
        let supplied = PctInputs {
            prior_filed_rate: Some(price(100 * factor, scale)),
            proposed_rate: Some(price(110 * factor, scale)),
            earlier_filed_cos: Some(Money::with_precision(Ccy::Usd, 100, precision).unwrap()),
            later_filed_cos: Some(Money::with_precision(Ccy::Usd, 105, precision).unwrap()),
        };
        let report = evaluate(supplied.clone()).unwrap();
        assert_eq!(report.inputs(), &supplied);
        assert_eq!(report.rate_change_percent(), Some(rational(10, 1)));
        assert_eq!(report.cos_change_percent(), Some(rational(5, 1)));
        assert_eq!(report.gap_percentage_points(), Some(rational(5, 1)));
        assert_eq!(report.disposition(), PctDisposition::BelowThreshold);
        assert_eq!(
            report.inputs().prior_filed_rate.as_ref().unwrap().scale(),
            scale
        );
        assert_eq!(
            report.inputs().earlier_filed_cos.unwrap().precision(),
            precision
        );
    }
}

#[test]
fn distinct_roles_and_reversal_conserve_the_signed_difference() {
    let rate_first = evaluate(inputs(price(20, 2), price(25, 2), 40, 60)).unwrap();
    let cos_first = evaluate(inputs(price(40, 2), price(60, 2), 20, 25)).unwrap();
    assert_eq!(rate_first.rate_change_percent(), Some(rational(25, 1)));
    assert_eq!(rate_first.cos_change_percent(), Some(rational(50, 1)));
    assert_eq!(rate_first.gap_percentage_points(), Some(rational(-25, 1)));
    assert_eq!(cos_first.rate_change_percent(), Some(rational(50, 1)));
    assert_eq!(cos_first.cos_change_percent(), Some(rational(25, 1)));
    assert_eq!(cos_first.gap_percentage_points(), Some(rational(25, 1)));
    assert_eq!(
        rate_first
            .gap_percentage_points()
            .unwrap()
            .checked_add(cos_first.gap_percentage_points().unwrap())
            .unwrap(),
        Rational::ZERO
    );
    // Arrival/field-construction order is irrelevant; semantic roles are not.
    let reordered = evaluate(PctInputs {
        later_filed_cos: Some(money(60)),
        proposed_rate: Some(price(25, 2)),
        earlier_filed_cos: Some(money(40)),
        prior_filed_rate: Some(price(20, 2)),
    })
    .unwrap();
    assert_eq!(reordered, rate_first);
}

#[test]
fn signed_full_width_denominators_cancel_without_abs_overflow() {
    let report = evaluate(inputs(
        price(i128::MIN, 38),
        price(i128::MIN, 38),
        i128::MIN,
        i128::MIN,
    ))
    .unwrap();
    assert_eq!(report.rate_change_percent(), Some(Rational::ZERO));
    assert_eq!(report.cos_change_percent(), Some(Rational::ZERO));
    assert_eq!(report.gap_percentage_points(), Some(Rational::ZERO));
    assert_eq!(report.disposition(), PctDisposition::BelowThreshold);
}

#[test]
fn threshold_comparison_does_not_subtract_or_multiply_out_of_range() {
    // -i128::MAX - 10 is unrepresentable, but comparing the gap with 10 is valid.
    let negative = evaluate(inputs(price(1, 0), price(0, 0), 100, i128::MAX)).unwrap();
    assert_eq!(negative.rate_change_percent(), Some(rational(-100, 1)));
    assert_eq!(
        negative.cos_change_percent(),
        Some(rational(i128::MAX - 100, 1))
    );
    assert_eq!(
        negative.gap_percentage_points(),
        Some(rational(-i128::MAX, 1))
    );
    assert_eq!(negative.disposition(), PctDisposition::BelowThreshold);

    // This reduced positive gap's denominator cannot safely be multiplied by 10.
    let tiny = evaluate(inputs(price(1, 0), price(1, 0), i128::MIN, i128::MIN + 1)).unwrap();
    assert_eq!(
        tiny.gap_percentage_points(),
        Some(rational(25, 1_u128 << 125))
    );
    assert_eq!(tiny.disposition(), PctDisposition::BelowThreshold);

    let positive = evaluate(inputs(price(100, 0), price(i128::MAX, 0), 100, 0)).unwrap();
    assert_eq!(
        positive.gap_percentage_points(),
        Some(rational(i128::MAX, 1))
    );
    assert_eq!(positive.disposition(), PctDisposition::AboveThreshold);
}

#[test]
fn display_overflow_does_not_erase_the_exact_report_or_decision() {
    let report = evaluate(inputs(price(100, 0), price(i128::MAX, 0), 100, 0)).unwrap();
    assert_eq!(
        report.display(&rule(RoundingMode::HalfEven)),
        Err(PctError::Arithmetic(UnitError::Overflow))
    );
    assert_eq!(report.gap_percentage_points(), Some(rational(i128::MAX, 1)));
    assert_eq!(report.disposition(), PctDisposition::AboveThreshold);
}

#[test]
fn unrepresentable_exact_arithmetic_refuses_without_rounding_or_clamping() {
    assert_eq!(
        evaluate(inputs(price(1, 0), price(i128::MAX, 0), 100, 100)),
        Err(PctError::Arithmetic(UnitError::Overflow))
    );
}

#[test]
fn explicitly_pinned_half_modes_retain_signed_rounding_witnesses() {
    let positive = evaluate(inputs(price(1, 0), price(1_100_000_005, 9), 100, 100)).unwrap();
    let negative = evaluate(inputs(price(1, 0), price(899_999_995, 9), 100, 100)).unwrap();
    assert_eq!(
        positive.gap_percentage_points(),
        Some(rational(20_000_001, 2_000_000))
    );
    assert_eq!(
        negative.gap_percentage_points(),
        Some(rational(-20_000_001, 2_000_000))
    );
    for (mode, positive_mantissa, negative_mantissa) in [
        (RoundingMode::HalfUp, 10_000_001, -10_000_000),
        (RoundingMode::HalfDown, 10_000_000, -10_000_001),
        (RoundingMode::HalfEven, 10_000_000, -10_000_000),
        (RoundingMode::HalfAwayFromZero, 10_000_001, -10_000_001),
        (RoundingMode::HalfTowardZero, 10_000_000, -10_000_000),
    ] {
        let pinned = rule(mode);
        let pos = positive.display(&pinned).unwrap();
        let neg = negative.display(&pinned).unwrap();
        assert_eq!(pos.rule(), &pinned);
        assert_eq!(neg.rule(), &pinned);
        let pos = pos.gap_percentage_points().unwrap();
        let neg = neg.gap_percentage_points().unwrap();
        assert_eq!(pos.mantissa(), positive_mantissa);
        assert_eq!(neg.mantissa(), negative_mantissa);
        assert_eq!(pos.rounding().remainder * 2, pos.rounding().denominator);
        assert_eq!(neg.rounding().remainder * 2, neg.rounding().denominator);
        assert!(!pos.rounding().negative);
        assert!(neg.rounding().negative);
        assert!(!pos.rounding().is_exact());
    }
    assert_eq!(positive.disposition(), PctDisposition::AboveThreshold);
    assert_eq!(negative.disposition(), PctDisposition::BelowThreshold);
}

#[test]
fn non_nearest_display_rules_refuse_even_when_values_would_be_exact() {
    let report = evaluate(inputs(price(1, 0), price(1, 0), 100, 100)).unwrap();
    for mode in [
        RoundingMode::Exact,
        RoundingMode::TowardZero,
        RoundingMode::AwayFromZero,
        RoundingMode::Floor,
        RoundingMode::Ceiling,
    ] {
        assert_eq!(
            report.display(&rule(mode)),
            Err(PctError::DisplayRuleNotNearest)
        );
    }
}
