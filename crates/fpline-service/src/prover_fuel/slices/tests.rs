//! These fixtures exercise the production schedule decoder and coverage
//! validator. Original source selection is covered by the service integration.
use super::*;

fn number(value: i64) -> JsonValue { JsonValue::Number(value.to_string()) }

fn reference(id: &str) -> JsonValue {
    object([
        ("fact_id", text(format!("ff_{}", hash(id.as_bytes())))),
        ("source_sha256", text("ab".repeat(32))),
        ("system_axis", JsonValue::Array(vec![text("urn:source"), text("SystemAxis")])),
    ])
}

fn row(id: &str, start: i64, end: i64, member: Option<&str>) -> JsonValue {
    object([
        ("id", text(id)), ("start_unix_secs", number(start)), ("end_unix_secs", number(end)),
        ("legal_fact", text(format!("lf_{}", hash(b"selected legal clause")))),
        ("zone", member.map_or(JsonValue::Null, |member| object([
            ("axis", JsonValue::Array(vec![text("urn:source"), text("ZoneAxis")])),
            ("member", JsonValue::Array(vec![text("urn:source"), text(member)])),
        ]))),
        ("determinant", reference(id)),
        ("rate", object([
            ("source_sha256", text("cd".repeat(32))),
            ("clause_start", number(0)), ("clause_end", number(20)),
            ("start", number(3)), ("end", number(5)), ("unit", text("percent")),
        ])),
    ])
}

fn fields(value: &mut JsonValue) -> &mut BTreeMap<String, JsonValue> {
    let JsonValue::Object(fields) = value else { panic!("fixture object"); };
    fields
}

fn period() -> TimeInterval {
    TimeInterval::new(Instant::from_unix_seconds(0), Instant::from_unix_seconds(100)).unwrap()
}

#[test]
fn every_declared_zone_requires_its_own_complete_nonoverlapping_annual_partition() {
    let good = vec![row("north-first", 0, 40, Some("North")), row("north-second", 40, 100, Some("North")),
        row("south-first", 0, 70, Some("South")), row("south-second", 70, 100, Some("South"))];
    assert!(SliceSchedule::decode(&JsonValue::Array(good.clone())).unwrap().covers(period()));
    for (index, field, value) in [(0, "start_unix_secs", 1), (1, "start_unix_secs", 39),
        (1, "start_unix_secs", 41), (1, "end_unix_secs", 99), (2, "start_unix_secs", -1)] {
        let mut bad = good.clone();
        fields(&mut bad[index]).insert(field.into(), number(value));
        assert!(!SliceSchedule::decode(&JsonValue::Array(bad)).unwrap().covers(period()));
    }
    let mut missing = good;
    missing.pop();
    assert!(!SliceSchedule::decode(&JsonValue::Array(missing)).unwrap().covers(period()));
}

#[test]
fn declaration_order_cannot_change_zone_identity_or_source_slice_order() {
    let rows = vec![row("north-first", 0, 50, Some("North")), row("north-second", 50, 100, Some("North")),
        row("south", 0, 100, Some("South"))];
    let forward = SliceSchedule::decode(&JsonValue::Array(rows.clone())).unwrap();
    let reverse = SliceSchedule::decode(&JsonValue::Array(rows.into_iter().rev().collect())).unwrap();
    let keys = |schedule: &SliceSchedule| schedule.slices.iter()
        .map(|slice| (slice.id.clone(), slice.zone_id.clone(), slice.period)).collect::<Vec<_>>();
    assert_eq!(keys(&forward), keys(&reverse));
    let mut zones: BTreeMap<&str, ScopeId> = BTreeMap::new();
    for slice in &forward.slices {
        let member = slice.zone.as_ref().unwrap().member.local_name.as_str();
        if let Some(previous) = zones.insert(member, slice.zone_id.clone()) { assert_eq!(previous, slice.zone_id); }
    }
    assert_ne!(zones["North"], zones["South"]);
}

#[test]
fn totals_cannot_be_mixed_with_members_or_with_a_different_zone_axis() {
    assert!(SliceSchedule::decode(&JsonValue::Array(vec![row("whole", 0, 100, None),
        row("north", 0, 100, Some("North"))])).is_none());
    let mut other = row("north", 0, 100, Some("North"));
    fields(fields(&mut other).get_mut("zone").unwrap()).insert("axis".into(),
        JsonValue::Array(vec![text("urn:source"), text("ServiceAxis")]));
    assert!(SliceSchedule::decode(&JsonValue::Array(vec![row("south", 0, 100, Some("South")), other])).is_none());
    let mut aliased = row("same-axis", 0, 100, Some("North"));
    fields(fields(&mut aliased).get_mut("zone").unwrap()).insert("axis".into(),
        JsonValue::Array(vec![text("urn:source"), text("SystemAxis")]));
    assert!(SliceSchedule::decode(&JsonValue::Array(vec![aliased])).is_none());
}

#[test]
fn duplicate_facts_and_caller_supplied_amounts_cannot_enter_a_schedule() {
    let first = row("first", 0, 50, None);
    let mut second = row("second", 50, 100, None);
    fields(&mut second).insert("determinant".into(), reference("first"));
    assert!(SliceSchedule::decode(&JsonValue::Array(vec![first.clone(), second])).is_none());
    let mut supplied = first;
    fields(fields(&mut supplied).get_mut("determinant").unwrap()).insert("amount".into(), number(1));
    assert!(SliceSchedule::decode(&JsonValue::Array(vec![supplied])).is_none());
    let mut absent = row("absent", 0, 100, None);
    fields(&mut absent).insert("determinant".into(), JsonValue::Null);
    let schedule = SliceSchedule::decode(&JsonValue::Array(vec![absent])).unwrap();
    assert!(schedule.covers(period()));
    assert!(!schedule.has_operands());
}

#[test]
fn a_rate_is_a_bounded_exact_original_clause_span() {
    let mut valid = row("one", 0, 100, None);
    assert!(SliceSchedule::decode(&JsonValue::Array(vec![valid.clone()])).is_some());
    fields(fields(&mut valid).get_mut("rate").unwrap()).insert("end".into(), number(21));
    assert!(SliceSchedule::decode(&JsonValue::Array(vec![valid])).is_none());
    let mut invalid = row("one", 0, 100, None);
    fields(&mut invalid).insert("start_unix_secs".into(), JsonValue::Number("0.0".into()));
    assert!(SliceSchedule::decode(&JsonValue::Array(vec![invalid])).is_none());
}
