//! Strict independent expectations. No expected value is derived from a run.
use std::collections::BTreeMap;

use fpline_claim::{LegalFactId, ScopeId};
use fpline_core::Digest;
use fpline_envelope::JsonValue;
use fpline_units::Rational;

use crate::fuel_inputs::codec::atoms::{array, field, fields, get, i32_value};

pub(super) const SCHEMA: &str = "fpline.index.oracle/1";
pub(super) const MAX_ROWS: usize = 64;
pub(super) const MAX_BYTES: u64 = 256 * 1024;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct CeilingValues {
    pub selected_notice_fact: LegalFactId,
    pub published_millionths: i128,
    pub prior_ceiling_units: i128,
    pub prior_filed_rate_units: i128,
    pub proposed_rate_units: Option<i128>,
    pub ceiling_lower_units: i128,
    pub ceiling_upper_units: i128,
    pub comparison: &'static str,
    pub change: &'static str,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct PctValues {
    pub gap_pp_exact: Rational,
    pub disposition: &'static str,
}

pub(super) struct Expected<T> {
    pub declaration_fingerprint: Digest,
    pub values: T,
}

pub(super) struct Oracle {
    pub index_year: i32,
    pub ceilings: BTreeMap<ScopeId, Expected<CeilingValues>>,
    pub pcts: BTreeMap<ScopeId, Expected<PctValues>>,
}

pub(super) fn ratio(value: Rational) -> String {
    format!("{}/{}", value.numerator(), value.denominator())
}

fn read_ratio(value: &str) -> Option<Rational> {
    let (numerator, denominator) = value.split_once('/')?;
    let parsed = Rational::new(numerator.parse().ok()?, denominator.parse().ok()?).ok()?;
    (ratio(parsed) == value).then_some(parsed)
}

fn units(value: &JsonValue) -> Option<i128> {
    let token = value.as_str()?;
    let amount: i128 = token.parse().ok()?;
    (amount >= 0 && amount.to_string() == token).then_some(amount)
}

fn identity(value: &JsonValue) -> Option<(ScopeId, Digest)> {
    let id = ScopeId::parse(field(value, "declaration_id").ok()?).ok()?;
    let token = field(value, "declaration_fingerprint").ok()?;
    let digest = Digest::parse_hex(token).ok()?;
    (digest.to_hex() == token).then_some((id, digest))
}

fn ceiling(value: &JsonValue) -> Option<(ScopeId, Expected<CeilingValues>)> {
    fields(value, &["declaration_id", "declaration_fingerprint", "selected_notice_fact",
        "published_millionths", "prior_ceiling_units", "prior_filed_rate_units",
        "proposed_rate_units", "ceiling_lower_units", "ceiling_upper_units", "comparison", "change"]).ok()?;
    let (id, declaration_fingerprint) = identity(value)?;
    let amount = |key| units(value.get(key)?);
    let published_millionths = amount("published_millionths")?;
    let ceiling_lower_units = amount("ceiling_lower_units")?;
    let ceiling_upper_units = amount("ceiling_upper_units")?;
    if published_millionths == 0 || ceiling_lower_units > ceiling_upper_units { return None; }
    let proposed_rate_units = match value.get("proposed_rate_units")? {
        JsonValue::Null => None,
        value => Some(units(value)?),
    };
    let comparison = match field(value, "comparison").ok()? {
        "within_ceiling" => "within_ceiling", "above_ceiling" => "above_ceiling",
        "rounding_tie" => "rounding_tie", _ => return None,
    };
    let change = match field(value, "change").ok()? {
        "increase" => "increase", "unchanged" => "unchanged",
        "decrease_required" => "decrease_required", "decrease_filed" => "decrease_filed",
        "undecidable" => "undecidable", _ => return None,
    };
    let values = CeilingValues {
        selected_notice_fact: LegalFactId::parse(field(value, "selected_notice_fact").ok()?).ok()?,
        published_millionths, prior_ceiling_units: amount("prior_ceiling_units")?,
        prior_filed_rate_units: amount("prior_filed_rate_units")?, proposed_rate_units,
        ceiling_lower_units, ceiling_upper_units, comparison, change,
    };
    Some((id, Expected { declaration_fingerprint, values }))
}

fn pct(value: &JsonValue) -> Option<(ScopeId, Expected<PctValues>)> {
    fields(value, &["declaration_id", "declaration_fingerprint", "gap_pp_exact", "disposition"]).ok()?;
    let (id, declaration_fingerprint) = identity(value)?;
    let gap_pp_exact = read_ratio(field(value, "gap_pp_exact").ok()?)?;
    let disposition = match field(value, "disposition").ok()? {
        "below_threshold" => "below_threshold", "above_threshold" => "above_threshold",
        "undecidable" => "undecidable", _ => return None,
    };
    Some((id, Expected { declaration_fingerprint, values: PctValues { gap_pp_exact, disposition } }))
}

impl Oracle {
    pub(super) fn parse(value: &JsonValue) -> Option<Self> {
        fields(value, &["schema", "index_year", "ceilings", "pcts"]).ok()?;
        if field(value, "schema").ok()? != SCHEMA { return None; }
        let index_year = i32_value(get(value, "index_year").ok()?).ok()?;
        if !(1995..=2100).contains(&index_year) { return None; }
        let mut ceilings = BTreeMap::new();
        for row in array(get(value, "ceilings").ok()?, MAX_ROWS).ok()? {
            let (id, expected) = ceiling(row)?;
            if ceilings.insert(id, expected).is_some() { return None; }
        }
        let mut pcts = BTreeMap::new();
        for row in array(get(value, "pcts").ok()?, MAX_ROWS).ok()? {
            let (id, expected) = pct(row)?;
            if pcts.insert(id, expected).is_some() { return None; }
        }
        if ceilings.is_empty() && pcts.is_empty() { return None; }
        Some(Self { index_year, ceilings, pcts })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fuel_inputs::codec::atoms::{number, object, text};

    fn row() -> JsonValue {
        object([("declaration_id", text("pct.example")),
            ("declaration_fingerprint", text(Digest::from_bytes([1; 32]))),
            ("gap_pp_exact", text("-15/1")), ("disposition", text("below_threshold"))])
    }
    fn panel(pcts: Vec<JsonValue>) -> JsonValue {
        object([("schema", text(SCHEMA)), ("index_year", number(2026)),
            ("ceilings", JsonValue::Array(vec![])), ("pcts", JsonValue::Array(pcts))])
    }
    #[test]
    fn independent_signed_expectation_is_preserved() {
        let oracle = Oracle::parse(&panel(vec![row()])).expect("valid declared PCT cohort");
        assert!(oracle.ceilings.is_empty());
        assert_eq!(oracle.pcts.values().next().unwrap().values.gap_pp_exact, Rational::new(-15, 1).unwrap());
    }
    #[test]
    fn duplicate_empty_extra_and_overbound_cohorts_refuse() {
        assert!(Oracle::parse(&panel(vec![])).is_none());
        assert!(Oracle::parse(&panel(vec![row(), row()])).is_none());
        assert!(Oracle::parse(&panel(vec![row(); MAX_ROWS + 1])).is_none());
        let JsonValue::Object(mut fields) = row() else { unreachable!() };
        fields.insert("computed_expected_value".into(), text("-15/1"));
        assert!(Oracle::parse(&panel(vec![JsonValue::Object(fields)])).is_none());
    }
    #[test]
    fn exact_amounts_have_one_canonical_representation() {
        for invalid in ["-0", "+1", "01", "1.0", "-1"] { assert!(units(&text(invalid)).is_none()); }
        for invalid in ["30/-2", "-30/2", "-15/0", "-15.0/1", "-15/01"] {
            assert!(read_ratio(invalid).is_none());
        }
        assert_eq!(units(&text("0")), Some(0));
        assert_eq!(read_ratio("10/1"), Some(Rational::new(10, 1).unwrap()));
    }
}
