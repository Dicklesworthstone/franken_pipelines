use super::*;

fn number(value: i64) -> JsonValue { JsonValue::Number(value.to_string()) }

fn declaration() -> JsonValue {
    object([
        ("legal_fact", text(format!("lf_{}", hash(b"synthetic selected true-up")))),
        ("instrument", text("synthetic-true-up-filing")),
        ("service", text("synthetic-tracker-service")),
        ("period", text("synthetic-annual-account")),
        ("covered_start_unix_secs", number(10)),
        ("covered_end_unix_secs", number(20)),
        ("effective_start_unix_secs", number(30)),
        ("effective_end_unix_secs", number(40)),
        ("source_sha256", text(Digest::from_bytes(sha256_bytes(b"synthetic original clause")))),
        ("clause_start", number(0)),
        ("clause_end", number(25)),
    ])
}

#[test]
fn coverage_and_legal_effective_time_are_independent_required_intervals() {
    let input = CoverageInputs::decode(&declaration()).unwrap();
    assert_eq!(input.covered.start(), Instant::from_unix_seconds(10));
    assert_eq!(input.covered.end(), Instant::from_unix_seconds(20));
    assert_eq!(input.effective.start(), Instant::from_unix_seconds(30));
    assert_eq!(input.effective.end(), Instant::from_unix_seconds(40));
    assert_ne!(input.covered, input.effective);
}

#[test]
fn malformed_or_numerically_injected_coverage_declarations_are_rejected() {
    for (field, value) in [
        ("covered_end_unix_secs", number(10)),
        ("effective_end_unix_secs", number(29)),
        ("covered_start_unix_secs", text("10")),
        ("covered_start_unix_secs", JsonValue::Number("01".into())),
        ("clause_start", JsonValue::Number("-0".into())),
        ("clause_start", number(-1)),
        ("clause_end", number(0)),
        ("clause_end", number(65_537)),
        ("source_sha256", text("00".repeat(32))),
        ("status", text("filed")),
        ("settled_credits", number(100)),
    ] {
        let mut declaration = declaration();
        let JsonValue::Object(fields) = &mut declaration else { unreachable!() };
        fields.insert(field.into(), value);
        assert!(CoverageInputs::decode(&declaration).is_none(), "{field}");
    }
    let mut missing = declaration();
    let JsonValue::Object(fields) = &mut missing else { unreachable!() };
    fields.remove("period");
    assert!(CoverageInputs::decode(&missing).is_none());
}
