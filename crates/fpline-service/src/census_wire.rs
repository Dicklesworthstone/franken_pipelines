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

pub(crate) fn key(row: &CensusKey) -> JsonValue {
    let system = match &row.system {
        FilingDimensionValue::Typed(value) => obj([("typed", JsonValue::string(value))]),
        FilingDimensionValue::Explicit(name) => obj([("explicit", JsonValue::Array(vec![
            JsonValue::string(&name.namespace), JsonValue::string(&name.local_name),
        ]))]),
    };
    obj([("cid", JsonValue::string(row.cid.as_str())), ("year", JsonValue::Number(row.year.to_string())),
        ("system", system)])
}

fn keys_in_page(rows: &BTreeSet<CensusKey>, page: &BTreeSet<&CensusKey>) -> JsonValue {
    JsonValue::Array(page.iter().filter(|key| rows.contains(**key)).map(|id| key(id)).collect())
}

fn tally(value: &CensusTally) -> JsonValue {
    obj([("matched", JsonValue::unsigned(value.matched.len() as u64)),
        ("denominator", JsonValue::unsigned(value.denominator.len() as u64))])
}

pub(crate) fn ratio(value: Rational) -> JsonValue {
    obj([("numerator", JsonValue::string(value.numerator().to_string())),
        ("denominator", JsonValue::string(value.denominator().to_string()))])
}

pub(crate) fn line(value: FiledDth) -> JsonValue {
    let (fact, dth) = match value {
        FiledDth::Absent => return JsonValue::Null,
        FiledDth::Nil { fact } => (fact, JsonValue::Null),
        FiledDth::Value { fact, dth } => (fact, ratio(dth)),
    };
    obj([("fact_id", JsonValue::string(format!("ff_{fact}"))), ("dth", dth)])
}

/// The aggregate and conformance decision always cover the full population.
/// Page both observed and oracle-only keys so every discrepancy is addressable.
/// Apply a reader's CID/year selection before pagination, keeping every system.
pub(super) fn data(result: &CensusResult, comparison: &CensusComparison, offset: usize, limit: usize,
    filer: Option<(&str, i32)>)
    -> Option<BTreeMap<String, JsonValue>>
{
    let mut all_keys: BTreeSet<_> = result.rows.keys().chain(&comparison.missing).collect();
    let total_keys = all_keys.len();
    if let Some((cid, year)) = filer {
        all_keys.retain(|id| id.cid.as_str() == cid && id.year == year);
    }
    let selected_keys = all_keys.len();
    if offset > selected_keys { return None; }
    let count = |n: usize| JsonValue::unsigned(n as u64);
    let mut fields = BTreeMap::new();
    if let Some((cid, year)) = filer {
        let members = all_keys.iter().filter(|&&id| result.rows.contains_key(id)).count();
        fields.insert("company_id".into(), JsonValue::string(cid));
        fields.insert("report_year".into(), JsonValue::Number(year.to_string()));
        fields.insert("member_count".into(), count(members));
        fields.insert("selected_key_count".into(), count(selected_keys));
    }
    let page: BTreeSet<_> = all_keys.into_iter().skip(offset).take(limit).collect();
    let end = offset + page.len();
    let decision = |v: Option<bool>| v.map_or(JsonValue::Null, JsonValue::Bool);
    let rows = page.iter().filter_map(|&id| result.rows.get(id).map(|row| (id, row))).map(|(id, row)| {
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
    fields.extend([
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
        ("row_count".into(), count(result.rows.len())), ("total_keys".into(), count(total_keys)),
        ("row_offset".into(), count(offset)), ("page_key_count".into(), count(page.len())),
        ("next_offset".into(), if end < selected_keys { count(end) } else { JsonValue::Null }),
        ("missing_line_30".into(), keys_in_page(&result.missing_line_30, &page)),
        ("missing_line_32".into(), keys_in_page(&result.missing_line_32, &page)),
        ("missing_line_30_count".into(), count(result.missing_line_30.len())),
        ("missing_line_32_count".into(), count(result.missing_line_32.len())),
        ("missing".into(), keys_in_page(&comparison.missing, &page)),
        ("unexpected".into(), keys_in_page(&comparison.unexpected, &page)),
        ("changed".into(), keys_in_page(&comparison.changed, &page)),
        ("outside_period".into(), keys_in_page(&comparison.outside_period, &page)),
        ("missing_count".into(), count(comparison.missing.len())),
        ("unexpected_count".into(), count(comparison.unexpected.len())),
        ("changed_count".into(), count(comparison.changed.len())),
        ("outside_period_count".into(), count(comparison.outside_period.len())),
    ]);
    Some(fields)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fpline_claim::{ScopeId, SourceSha256};
    use fpline_core::hash::hash;
    use fpline_ratebase::census::{CensusPins, Page520Filing, comparison::{FrozenCensusPanel, ExpectedCensusRow, compare_measured_census}, run_page520};
    use fpline_time::Instant;

    #[test]
    fn every_oracle_only_key_has_a_page_and_cannot_change_the_measured_denominator() {
        let pin = |byte: &str| SourceSha256::parse_hex(&byte.repeat(32)).unwrap();
        let pins = CensusPins { snapshot: pin("11"), linkbase: pin("22"), tolerance_row: pin("33") };
        let cut = Instant::from_unix_seconds(100);
        let filing = Page520Filing {
            key: CensusKey { cid: ScopeId::parse("C000118").unwrap(), year: 2024,
                system: FilingDimensionValue::Typed("b".into()) },
            filing_id: ScopeId::parse("original").unwrap(), source: pins.snapshot, published: cut,
            total_or_default_member: false,
            receipts_16: FiledDth::Value { dth: Rational::from_integer(2), fact: hash(b"16") },
            deliveries_30: FiledDth::Value { dth: Rational::from_integer(2), fact: hash(b"30") },
            lauf_32: FiledDth::Absent, filed_total_34: FiledDth::Absent,
        };
        let mut oracle_key = filing.key.clone();
        oracle_key.system = FilingDimensionValue::Typed("a".into());
        let expected = ExpectedCensusRow {
            filing_id: filing.filing_id.clone(), source: filing.source, published: filing.published,
            receipts_state: ReceiptsState::Positive, present_30_32_34: (true, false, false),
            filed_arithmetic: None, complete_receipts: None, zero_fill_receipts: Some(true),
        };
        let oracle = FrozenCensusPanel { manifest: pin("44"), pins, cut,
            rows: BTreeMap::from([(oracle_key.clone(), expected)]) };
        let measured = run_page520(std::slice::from_ref(&filing), cut, pins).unwrap();
        let comparison = compare_measured_census(&measured, &oracle);
        let first = data(&measured, &comparison, 0, 1, None).unwrap();
        let second = data(&measured, &comparison, 1, 1, None).unwrap();
        assert_eq!(first["rows"], JsonValue::Array(vec![]));
        assert_eq!(first["missing"], JsonValue::Array(vec![key(&oracle_key)]));
        assert_eq!(first["next_offset"], JsonValue::unsigned(1));
        assert_eq!(second["unexpected"], JsonValue::Array(vec![key(&filing.key)]));
        assert_eq!(second["missing_line_32"], JsonValue::Array(vec![key(&filing.key)]));
        assert_eq!(second["next_offset"], JsonValue::Null);
        assert_eq!(first["zero_fill_receipts"], second["zero_fill_receipts"]);
        assert_eq!(first["total_keys"], JsonValue::unsigned(2));
        assert_eq!(second["missing_count"], JsonValue::unsigned(1));

        // A second system, a prior year and a different carrier cannot
        // contaminate the selected members or change the whole-panel verdict.
        let mut other_system = filing.clone();
        other_system.key.system = FilingDimensionValue::Typed("c".into());
        let mut prior = filing.clone();
        prior.key.year = 2023;
        let mut other = filing.clone();
        other.key.cid = ScopeId::parse("C000117").unwrap();
        let measured = run_page520(&[prior, other, filing.clone(), other_system.clone()], cut, pins).unwrap();
        let comparison = compare_measured_census(&measured, &oracle);
        let filer = Some(("C000118", 2024));
        let selected = data(&measured, &comparison, 0, 3, filer).unwrap();
        assert_eq!(selected["member_count"], JsonValue::unsigned(2));
        assert_eq!(selected["selected_key_count"], JsonValue::unsigned(3));
        assert_eq!(selected["total_keys"], JsonValue::unsigned(5));
        assert_eq!(selected["missing"], JsonValue::Array(vec![key(&oracle_key)]));
        assert_eq!(selected["missing_line_32"], JsonValue::Array(vec![key(&filing.key), key(&other_system.key)]));
        assert_eq!(selected["next_offset"], JsonValue::Null);
        assert_eq!(selected["zero_fill_receipts"].get("denominator"), Some(&JsonValue::unsigned(4)));
        let last = data(&measured, &comparison, 2, 1, filer).unwrap();
        assert_eq!(last["unexpected"], JsonValue::Array(vec![key(&other_system.key)]));
        assert_eq!(last["next_offset"], JsonValue::Null);
        assert!(data(&measured, &comparison, 4, 1, filer).is_none());
    }
}
