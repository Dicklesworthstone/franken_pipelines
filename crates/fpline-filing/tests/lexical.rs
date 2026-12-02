//! Synthetic lexical checks. These do not qualify any official filing mapping.
use fpline_filing::lexical::{
    DateSupport, Decimal, LexicalError, MAX_DATE_BYTES, MAX_DATE_MEMBERS,
    MAX_DECIMAL_BYTES, MAX_DURATION_BYTES, parse_decimal, parse_duration,
    parse_duration_hours, parse_peak_dates,
};
use fpline_money::{Ccy, Money};
use fpline_time::CivilDate;
use fpline_units::Rational;

fn decimal(mantissa: i128, scale: u8) -> Decimal {
    Decimal { mantissa, scale, source_scale: scale }
}
fn date(year: i32, month: u8, day: u8) -> CivilDate {
    CivilDate::new(year, month, day).unwrap()
}

#[test]
fn decimal_values_keep_sign_scale_and_source_precision_without_binary_floats() {
    for (raw, expected) in [
        ("697800000.000", decimal(697800000000, 3)),
        ("-123.4500", decimal(-1234500, 4)),
        ("+001.2300", decimal(12300, 4)),
        ("\t 0.00\r\n", decimal(0, 2)),
        ("-0.000", decimal(0, 3)),
        (".125", decimal(125, 3)),
        ("1.", decimal(1, 0)),
        ("9007199254740993", decimal(9007199254740993, 0)),
    ] {
        assert_eq!(parse_decimal(raw).unwrap(), expected, "{raw}");
    }
    assert_eq!(parse_decimal("-123.4500").unwrap().as_rational().unwrap(),
        Rational::new(-2469, 20).unwrap());
    assert_ne!(parse_decimal("1.2").unwrap(), parse_decimal("1.20").unwrap());
    assert_eq!(parse_decimal("1.2").unwrap().as_rational().unwrap(),
        parse_decimal("1.20").unwrap().as_rational().unwrap());
}

#[test]
fn scientific_notation_changes_value_scale_exactly_and_retains_fractional_zeros() {
    for (raw, expected) in [
        ("1.230e2", decimal(1230, 1)),
        ("-12.300E+1", decimal(-12300, 2)),
        ("1.20e-3", decimal(120, 5)),
        ("1e-3", decimal(1, 3)),
        ("1e3", decimal(1000, 0)),
        ("1.00e2", decimal(100, 0)),
        ("1e-38", decimal(1, 38)),
        ("0e2147483647", decimal(0, 0)),
    ] {
        assert_eq!(parse_decimal(raw).unwrap(), expected, "{raw}");
    }
    assert_eq!(parse_decimal("1e38").unwrap().mantissa, 10_i128.pow(38));
    assert_eq!(parse_decimal("1e-39"), Err(LexicalError::Precision));
    // Precision is not silently trimmed to fit the representation.
    assert_eq!(parse_decimal("1.00e-37"), Err(LexicalError::Precision));
}

#[test]
fn signed_integer_boundaries_and_exponents_are_checked_without_panics() {
    assert_eq!(parse_decimal(&i128::MAX.to_string()).unwrap(), decimal(i128::MAX, 0));
    assert_eq!(parse_decimal(&i128::MIN.to_string()).unwrap(), decimal(i128::MIN, 0));
    for raw in [
        "170141183460469231731687303715884105728",
        "-170141183460469231731687303715884105729",
        "170141183460469231731687303715884105727e1",
        "1e39", "1e2147483648", "1e-2147483648",
    ] {
        assert_eq!(parse_decimal(raw), Err(LexicalError::Overflow), "{raw}");
    }
    assert_eq!(parse_decimal(&"0".repeat(MAX_DECIMAL_BYTES)).unwrap(), decimal(0, 0));
    assert_eq!(parse_decimal(&"0".repeat(MAX_DECIMAL_BYTES + 1)), Err(LexicalError::ResourceLimit));
}

#[test]
fn decimal_grammar_refuses_nonfinite_grouped_and_ambiguous_tokens() {
    for raw in ["", " ", ".", "+", "-", "1..2", "1e", "1e+", "1e-", "1e2e3",
        "1 2", "1_000", "1,000", "$1.00", "(1)", "NaN", "INF", "-INF", "Infinity",
        "１２", "١", "\u{a0}1", "1\0", "1\u{b}", "private_source_value"] {
        assert_eq!(parse_decimal(raw), Err(LexicalError::InvalidDecimal), "{raw:?}");
    }
    let error = parse_decimal("private_source_value").unwrap_err();
    assert!(!format!("{error}").contains("private_source_value"));
    assert!(!format!("{error:?}").contains("private_source_value"));
}

#[test]
fn exact_major_to_minor_conversion_preserves_money_encoding_precision() {
    let parsed = parse_decimal("-12.300").unwrap();
    let money = parsed.to_money(Ccy::Usd, 1).unwrap();
    assert_eq!(money.minor(), -1230);
    assert_eq!(money.ccy(), Ccy::Usd);
    assert_eq!(money.wire_scale(), 3);
    assert_eq!(money.source_scale(), 3);
    assert_eq!(money.reporting_scale(), 1);
    assert_eq!(money.to_parts().mantissa, -12300);
    let decoded = Money::decode(&money.encode().unwrap()).unwrap();
    assert_eq!(decoded, money);
    assert_eq!(decoded.to_parts(), money.to_parts());
    assert_eq!(decoded.source_scale(), money.source_scale());
    assert_eq!(parse_decimal("1.230e2").unwrap().to_money(Ccy::Cad, 0).unwrap().minor(), 12300);
    assert_eq!(parse_decimal("10").unwrap().to_money(Ccy::Usd, 0).unwrap().wire_scale(), 0);
    assert_eq!(parse_decimal("-0.000").unwrap().to_money(Ccy::Usd, 3).unwrap().source_scale(), 3);
}

#[test]
fn money_conversion_refuses_fractional_minor_units_and_overflow() {
    for raw in ["0.001", "-0.001", "1.234", "-1.234", "1e-38"] {
        assert_eq!(parse_decimal(raw).unwrap().to_money(Ccy::Usd, 2),
            Err(LexicalError::FractionalMinorUnit), "{raw}");
    }
    assert_eq!(parse_decimal(&i128::MAX.to_string()).unwrap().to_money(Ccy::Usd, 0),
        Err(LexicalError::Overflow));
    let full_minor = Decimal { mantissa: i128::MIN, scale: 2, source_scale: 2 };
    assert_eq!(full_minor.to_money(Ccy::Usd, 2).unwrap().minor(), i128::MIN);
    assert_eq!(decimal(100, 2).to_money(Ccy::Usd, 39), Err(LexicalError::Precision));
    for invalid in [Decimal { mantissa: 1, scale: 39, source_scale: 0 },
        Decimal { mantissa: 1, scale: 0, source_scale: 39 }] {
        assert_eq!(invalid.to_money(Ccy::Usd, 2), Err(LexicalError::Precision));
        assert_eq!(invalid.as_rational(), Err(LexicalError::Precision));
    }
}

#[test]
fn p508_duration_examples_are_exact_hours_with_raw_tokens_retained() {
    for (raw, expected) in [
        ("PT8081H", decimal(8081, 0)), ("PT8685H", decimal(8685, 0)),
        ("PT0H", decimal(0, 0)), ("P1DT2H", decimal(26, 0)),
        ("P1D", decimal(24, 0)), ("P0.5D", decimal(12, 0)),
        ("PT1H30M", decimal(15, 1)), ("PT90M", decimal(15, 1)),
        ("PT1.50H", decimal(15, 1)), ("PT36S", decimal(1, 2)),
        ("PT0.36S", decimal(1, 4)), ("PT0H0M0S", decimal(0, 0)),
        ("  P1DT2H\n", decimal(26, 0)),
    ] {
        let duration = parse_duration(raw).unwrap();
        assert_eq!(duration.raw_token(), raw);
        assert_eq!(duration.decimal_hours().unwrap(), expected, "{raw}");
        assert_eq!(duration.hours(), expected.as_rational().unwrap());
        assert_eq!(parse_duration_hours(raw).unwrap(), expected);
    }
}

#[test]
fn recurring_hours_remain_exact_rationals_and_are_never_rounded_to_decimals() {
    for (raw, numerator, denominator) in [("PT1M", 1, 60), ("PT1S", 1, 3600),
        ("PT1H1M", 61, 60), ("PT0.1S", 1, 36000)] {
        assert_eq!(parse_duration(raw).unwrap().hours(), Rational::new(numerator, denominator).unwrap());
        assert_eq!(parse_duration_hours(raw), Err(LexicalError::NonTerminatingDecimal));
    }
}

#[test]
fn duration_grammar_and_arithmetic_fail_closed() {
    for raw in ["", "P", "PT", "P1DT", "P1H", "PT1D", "PT1H2H", "PT1S2M",
        "PT1.5H30M", "P1.5DT1H", "P1D1D", "PT.5H", "PT1.H", "PT1..2H", "PT-1H",
        "-PT1H", "+PT1H", "PT1e3H", "PT1,5H", "P 1D", "PT1Hjunk", "PT1H\0", "ＰＴ１Ｈ"] {
        assert_eq!(parse_duration(raw), Err(LexicalError::InvalidDuration), "{raw:?}");
    }
    for raw in ["P1Y", "P1M", "P1W"] {
        assert_eq!(parse_duration(raw), Err(LexicalError::UnsupportedDuration), "{raw}");
    }
    assert_eq!(parse_duration(&format!("P{}D", i128::MAX)), Err(LexicalError::Overflow));
    assert_eq!(parse_duration(&format!("PT0.{}1H", "0".repeat(38))), Err(LexicalError::Precision));
    assert_eq!(parse_duration(&"P".repeat(MAX_DURATION_BYTES + 1)), Err(LexicalError::ResourceLimit));
}

#[test]
fn p518_examples_preserve_single_list_and_inclusive_range_support() {
    let single = parse_peak_dates("February 4, 2022").unwrap();
    assert_eq!(single.raw_token(), "February 4, 2022");
    assert_eq!(single.support(), &DateSupport::Single(date(2022, 2, 4)));
    let list = parse_peak_dates("06/22/2021, 06/23/2021, 06/24/2021").unwrap();
    assert_eq!(list.support(), &DateSupport::List(vec![date(2021, 6, 22), date(2021, 6, 23), date(2021, 6, 24)]));
    let range = parse_peak_dates("April 30 - May 2, 2021").unwrap();
    assert_eq!(range.support(), &DateSupport::InclusiveRange { start: date(2021, 4, 30), end: date(2021, 5, 2) });
    assert!(range.support().contains(date(2021, 5, 1)));
    assert!(range.support().contains(date(2021, 5, 2)));
    assert!(!range.support().contains(date(2021, 5, 3)));
    assert_eq!(range.raw_token(), "April 30 - May 2, 2021");
}

#[test]
fn explicit_date_lists_do_not_invent_contiguous_observations_or_drop_repetitions() {
    let raw = "\t06/24/2021, 06/22/2021, 06/22/2021\n";
    let parsed = parse_peak_dates(raw).unwrap();
    assert_eq!(parsed.raw_token(), raw);
    assert_eq!(parsed.support(), &DateSupport::List(vec![date(2021, 6, 24), date(2021, 6, 22), date(2021, 6, 22)]));
    assert!(!parsed.support().contains(date(2021, 6, 23)));
    assert_eq!(parse_peak_dates("February 4, 2022, February 6, 2022").unwrap().into_support(),
        DateSupport::List(vec![date(2022, 2, 4), date(2022, 2, 6)]));
    assert_eq!(parse_peak_dates("2021-06-22, 2021-06-24").unwrap().into_support(),
        DateSupport::List(vec![date(2021, 6, 22), date(2021, 6, 24)]));
}

#[test]
fn explicit_date_ranges_handle_leap_days_and_year_boundaries_without_clock_inference() {
    for (raw, start, end) in [
        ("02/28/2020 - 03/01/2020", date(2020, 2, 28), date(2020, 3, 1)),
        ("December 31, 2020 - January 1, 2021", date(2020, 12, 31), date(2021, 1, 1)),
        ("2021-04-30 - 2021-05-02", date(2021, 4, 30), date(2021, 5, 2)),
        ("April 30 – May 2, 2021", date(2021, 4, 30), date(2021, 5, 2)),
    ] {
        assert_eq!(parse_peak_dates(raw).unwrap().into_support(), DateSupport::InclusiveRange { start, end }, "{raw}");
    }
    assert_eq!(parse_peak_dates("02/29/2020").unwrap().into_support(), DateSupport::Single(date(2020, 2, 29)));
    // The shared year cannot silently become a cross-year range.
    assert_eq!(parse_peak_dates("December 31 - January 1, 2021"), Err(LexicalError::InvalidDate));
}

#[test]
fn invalid_incomplete_and_unbounded_date_support_is_refused() {
    for raw in ["", " ", "February 4", "06/22/21", "2021", "02/29/2021", "13/01/2021",
        "04/31/2021", "00/01/2021", "01/00/2021", "2021-02-29", "February 4, 0000",
        "April 30 - May 2", "May 2 - April 30, 2021", "06/22/2021,", "06/22/2021,,06/24/2021",
        "Feb 4, 2022", "June 22-24, 2021", "2021-06-22T00:00:00Z", "06/22/2021 - 06/24/2021 - 06/25/2021",
        "\u{a0}06/22/2021", "06/22/2021\0", "private_source_value"] {
        assert_eq!(parse_peak_dates(raw), Err(LexicalError::InvalidDate), "{raw:?}");
    }
    let members = std::iter::repeat_n("01/01/2021", MAX_DATE_MEMBERS).collect::<Vec<_>>().join(",");
    assert!(matches!(parse_peak_dates(&members).unwrap().into_support(), DateSupport::List(values) if values.len() == MAX_DATE_MEMBERS));
    assert_eq!(parse_peak_dates(&format!("{members},01/01/2021")), Err(LexicalError::ResourceLimit));
    assert_eq!(parse_peak_dates(&"x".repeat(MAX_DATE_BYTES + 1)), Err(LexicalError::ResourceLimit));
}
