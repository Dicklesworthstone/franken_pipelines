use super::*;
use std::collections::BTreeMap;

fn fields(value: &mut JsonValue) -> &mut BTreeMap<String, JsonValue> {
    let JsonValue::Object(fields) = value else { panic!("fixture object"); };
    fields
}

fn reference(name: &[u8]) -> JsonValue {
    object([
        ("fact_id", text(format!("ff_{}", hash(name)))),
        ("source_sha256", text("ab".repeat(32))),
        ("system_axis", JsonValue::Array(vec![text("urn:forecast"), text("SystemAxis")])),
    ])
}

fn input() -> JsonValue {
    object([
        ("start_unix_secs", JsonValue::Number("100".into())),
        ("end_unix_secs", JsonValue::Number("200".into())),
        ("forecast_cost", reference(b"forecast-cost")),
        ("forecast_determinant", reference(b"forecast-determinant")),
        ("policy", text(POLICY)),
        ("clause", object([
            ("instrument", text("next-period-tracker")),
            ("legal_fact", text(format!("lf_{}", hash(b"next-period-clause")))),
            ("source_sha256", text("cd".repeat(32))),
            ("clause_start", JsonValue::unsigned(0)),
            ("clause_end", JsonValue::unsigned(100)),
        ])),
        ("floor", JsonValue::Null),
        ("cap", JsonValue::Null),
    ])
}

#[test]
fn projection_roles_are_selectors_and_absence_is_explicit() {
    let mut declared = input();
    assert!(ProjectionInputs::decode(&declared).unwrap().has_operands());
    fields(&mut declared).insert("forecast_cost".into(), JsonValue::Null);
    assert!(ProjectionInputs::decode(&declared).unwrap().has_operands());
    fields(&mut declared).insert("forecast_determinant".into(), JsonValue::Null);
    assert!(!ProjectionInputs::decode(&declared).unwrap().has_operands());
    fields(&mut declared).insert("opening".into(), text("15"));
    assert!(ProjectionInputs::decode(&declared).is_none());

    let mut duplicate = input();
    fields(&mut duplicate).insert("forecast_determinant".into(), reference(b"forecast-cost"));
    assert!(ProjectionInputs::decode(&duplicate).is_none());
    let mut supplied = input();
    fields(fields(&mut supplied).get_mut("forecast_cost").unwrap()).insert("amount".into(), text("20"));
    assert!(ProjectionInputs::decode(&supplied).is_none());
}

#[test]
fn only_the_explicit_supported_policy_and_bounded_source_spans_decode() {
    for (field, value) in [
        ("policy", text("infer_from_balance")),
        ("start_unix_secs", JsonValue::Number("0100".into())),
        ("start_unix_secs", JsonValue::Number("200".into())),
        ("end_unix_secs", JsonValue::Number("100.5".into())),
        ("floor", text("0")),
        ("cap", object([
            ("start", JsonValue::unsigned(99)),
            ("end", JsonValue::unsigned(101)),
            ("unit", text("percent")),
        ])),
    ] {
        let mut declared = input();
        fields(&mut declared).insert(field.into(), value);
        assert!(ProjectionInputs::decode(&declared).is_none(), "{field}");
    }
    let mut declared = input();
    fields(&mut declared).insert("floor".into(), object([
        ("start", JsonValue::unsigned(20)),
        ("end", JsonValue::unsigned(21)),
        ("unit", text("fraction")),
    ]));
    assert!(ProjectionInputs::decode(&declared).is_some());
    fields(fields(&mut declared).get_mut("clause").unwrap()).insert("clause_end".into(), JsonValue::unsigned(70_000));
    assert!(ProjectionInputs::decode(&declared).is_none());
}

#[test]
fn bounds_consume_whole_source_tokens_and_preserve_negative_credit_rates() {
    let bytes = b"Floor -5 percent and cap 10 percent.";
    let clause = ClauseSelector {
        instrument: ScopeId::parse("next-period-tracker").unwrap(),
        fact: LegalFactId::parse(&format!("lf_{}", hash(b"clause"))).unwrap(),
        source: SourceSha256::parse_hex(&"ab".repeat(32)).unwrap(),
        start: 0, end: bytes.len(),
    };
    let position = |token: &str| std::str::from_utf8(bytes).unwrap().find(token).unwrap();
    let floor = BoundSelector { start: position("-5"), end: position("-5") + 2, percent: true };
    let cap = BoundSelector { start: position("10"), end: position("10") + 2, percent: true };
    let (value, source) = bound(Some(&floor), &clause, bytes).unwrap();
    assert_eq!(value, Some(Rational::new(-1, 20).unwrap()));
    assert_eq!(source.get("unit"), Some(&text("percent")));
    assert_eq!(bound(Some(&cap), &clause, bytes).unwrap().0, Some(Rational::new(1, 10).unwrap()));
    let clipped_sign = BoundSelector { start: floor.start + 1, ..floor.clone() };
    let clipped_digit = BoundSelector { start: cap.start + 1, ..cap.clone() };
    assert_eq!(bound(Some(&clipped_sign), &clause, bytes), Err(270));
    assert_eq!(bound(Some(&clipped_digit), &clause, bytes), Err(270));
    assert_eq!(bound(None, &clause, bytes).unwrap(), (None, JsonValue::Null));
}

#[test]
fn adjacent_forecast_preserves_the_source_owned_civil_offset() {
    let period = |year, offset| {
        let date = |year| Instant::from_utc(CivilDate::new(year, 1, 1).unwrap(), 0, 0, 0)
            .unwrap().checked_add_seconds(offset).unwrap();
        TimeInterval::new(date(year), date(year + 1)).unwrap()
    };
    for offset in [-14 * 3600, -5 * 3600 - 30 * 60, 0, 5 * 3600 + 30 * 60, 14 * 3600] {
        assert!(adjacent_annual_periods(2025, period(2025, offset), period(2026, offset)));
    }
    for offset in [-14 * 3600 - 60, 30, 14 * 3600 + 60] {
        assert!(!adjacent_annual_periods(2025, period(2025, offset), period(2026, offset)));
    }
    assert!(!adjacent_annual_periods(2025, period(2025, 0), period(2026, 3600)));
    assert!(!adjacent_annual_periods(2025, period(2025, 0), period(2027, 0)));
}

#[test]
fn original_policy_bounds_have_no_implicit_hundred_percent_limit() {
    let bytes = b"Floor -150 percent and cap 200 percent.";
    let clause = ClauseSelector {
        instrument: ScopeId::parse("next-period-tracker").unwrap(),
        fact: LegalFactId::parse(&format!("lf_{}", hash(b"wide-bound-clause"))).unwrap(),
        source: SourceSha256::parse_hex(&"ab".repeat(32)).unwrap(),
        start: 0, end: bytes.len(),
    };
    for (token, expected) in [("-150", Rational::new(-3, 2).unwrap()), ("200", Rational::from_integer(2))] {
        let start = std::str::from_utf8(bytes).unwrap().find(token).unwrap();
        let selector = BoundSelector { start, end: start + token.len(), percent: true };
        assert_eq!(bound(Some(&selector), &clause, bytes).unwrap().0, Some(expected));
    }
}
