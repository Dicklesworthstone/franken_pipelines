//! The three Page 520 denominators and each row's immutable filing evidence.
use std::collections::{BTreeMap, BTreeSet};

use fpline_claim::FilingDimensionValue;
use fpline_envelope::JsonValue;
use fpline_ratebase::census::{
    CensusKey, CensusResult, CensusTally, FiledDth, ReceiptsState, comparison::CensusComparison,
};
use fpline_units::Rational;

fn obj<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

fn key(row: &CensusKey) -> JsonValue {
    let system = match &row.system {
        FilingDimensionValue::Typed(value) => obj([("typed", JsonValue::string(value))]),
        FilingDimensionValue::Explicit(name) => obj([("explicit", JsonValue::Array(vec![
            JsonValue::string(&name.namespace), JsonValue::string(&name.local_name),
        ]))]),
    };
    obj([("cid", JsonValue::string(row.cid.as_str())), ("year", JsonValue::Number(row.year.to_string())),
        ("system", system)])
}

fn keys(rows: &BTreeSet<CensusKey>) -> JsonValue { JsonValue::Array(rows.iter().map(key).collect()) }

fn tally(value: &CensusTally) -> JsonValue {
    obj([("matched", JsonValue::unsigned(value.matched.len() as u64)),
        ("denominator", JsonValue::unsigned(value.denominator.len() as u64))])
}

fn ratio(value: Rational) -> JsonValue {
    obj([("numerator", JsonValue::string(value.numerator().to_string())),
        ("denominator", JsonValue::string(value.denominator().to_string()))])
}

fn line(value: FiledDth) -> JsonValue {
    let (fact, dth) = match value {
        FiledDth::Absent => return JsonValue::Null,
        FiledDth::Nil { fact } => (fact, JsonValue::Null),
        FiledDth::Value { fact, dth } => (fact, ratio(dth)),
    };
    obj([("fact_id", JsonValue::string(format!("ff_{fact}"))), ("dth", dth)])
}

pub(super) fn data(result: &CensusResult, comparison: &CensusComparison) -> BTreeMap<String, JsonValue> {
    let decision = |v: Option<bool>| v.map_or(JsonValue::Null, JsonValue::Bool);
    let rows = result.rows.iter().map(|(id, row)| {
        let f = &row.filing;
        let state = match row.receipts_state {
            ReceiptsState::Missing => "missing", ReceiptsState::Nonpositive => "nonpositive",
            ReceiptsState::Positive => "positive",
        };
        obj([("key", key(id)), ("filing_id", JsonValue::string(f.filing_id.as_str())),
            ("published_unix_secs", JsonValue::Number(f.published.unix_seconds().to_string())),
            ("source_sha256", JsonValue::string(f.source.to_hex())), ("receipts_state", JsonValue::string(state)),
            ("lines", obj([("16", line(f.receipts_16)), ("30", line(f.deliveries_30)),
                ("32", line(f.lauf_32)), ("34", line(f.filed_total_34))])),
            ("tolerance_dth", row.tolerance_dth.map_or(JsonValue::Null, ratio)),
            ("filed_arithmetic", decision(row.filed_arithmetic)), ("complete_receipts", decision(row.complete_receipts)),
            ("zero_fill_receipts", decision(row.zero_fill_receipts))])
    }).collect();
    let presence = result.presence.iter().map(|((d, l, t), members)| obj([
        ("line_30", JsonValue::Bool(*d)), ("line_32", JsonValue::Bool(*l)), ("line_34", JsonValue::Bool(*t)),
        ("count", JsonValue::unsigned(members.len() as u64)),
    ])).collect();
    BTreeMap::from([
        ("ka_id".into(), JsonValue::string("KA-RB-04")), ("known_answer_qualified".into(), JsonValue::Bool(false)), ("recipe".into(), JsonValue::string("census")),
        ("conforms".into(), JsonValue::Bool(comparison.agrees())), ("same_inputs".into(), JsonValue::Bool(comparison.same_inputs)),
        ("cut_unix_secs".into(), JsonValue::Number(result.cut.unix_seconds().to_string())),
        ("snapshot_sha256".into(), JsonValue::string(result.pins.snapshot.to_hex())),
        ("linkbase_sha256".into(), JsonValue::string(result.pins.linkbase.to_hex())),
        ("tolerance_sha256".into(), JsonValue::string(result.pins.tolerance_row.to_hex())),
        ("oracle_sha256".into(), JsonValue::string(comparison.manifest.to_hex())),
        ("filed_arithmetic".into(), tally(&result.filed_arithmetic)), ("complete_receipts".into(), tally(&result.complete_receipts)),
        ("zero_fill_receipts".into(), tally(&result.zero_fill_receipts)), ("rows".into(), JsonValue::Array(rows)),
        ("presence".into(), JsonValue::Array(presence)),
        ("missing_line_30".into(), keys(&result.missing_line_30)), ("missing_line_32".into(), keys(&result.missing_line_32)),
        ("missing".into(), keys(&comparison.missing)), ("unexpected".into(), keys(&comparison.unexpected)),
        ("changed".into(), keys(&comparison.changed)), ("outside_period".into(), keys(&comparison.outside_period)),
    ])
}
