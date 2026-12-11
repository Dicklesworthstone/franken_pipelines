//! Verify the selected 2020 number at its original physical DBF record.
use super::*;
use crate::filing_store::{RetainedFilingSource, guard_filing_consumer_scope};
use fpline_claim::FilingDecisionScope;
use fpline_xbrl::{DbfLimits, DbfValue, decode_dbf};
use std::collections::BTreeSet;

pub(super) struct KeyFields {
    respondent: String,
    year: String,
    row: String,
    current: String,
}

impl KeyFields {
    pub(super) fn parse(value: &JsonValue) -> Option<Self> {
        fields(value, &["respondent", "year", "row", "current"]).ok()?;
        let read = |key| {
            let name = field(value, key).ok()?;
            (name.len() <= 10 && name.is_ascii() && !name.chars().any(char::is_control)).then(|| name.to_owned())
        };
        let keys = Self { respondent: read("respondent")?, year: read("year")?, row: read("row")?, current: read("current")? };
        ([&keys.respondent, &keys.year, &keys.row, &keys.current].map(|key| key.to_ascii_lowercase())
            .into_iter().collect::<BTreeSet<_>>().len() == 4).then_some(keys)
    }

    pub(super) fn verify(&self, node: &ServiceNode, panel: &ResolvedKeystone,
        original: Option<&RetainedFilingSource>, scope: &FilingDecisionScope, anchor: &Anchor,
        context: &ViewContext<'_>) -> Option<bool> {
        let mut usage = context.usage.clone();
        usage.form = DisclosureForm::FreeText;
        let raw_context = ViewContext { usage: &usage, ..*context };
        if !matches!(guard_filing_consumer_scope(&node.ledger, scope, &raw_context, anchor,
            anchor.record_time.observed_at()).ok()?, Projected::Visible(())) { return None; }
        let Some(selected) = panel.years.get(&2020)?.result.as_ref().ok() else { return Some(false); };
        let record = panel.sources.get(selected.filing.fact().id())?;
        let source = original?;
        if record.fact.source_sha256() != source.raw.source_sha256 { return None; }
        let mut reader = node.cas.open_verified(source.raw.cas_root).ok()?;
        if reader.manifest().total_bytes > DbfLimits::default().max_dbf_bytes as u64 { return None; }
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).ok()?;
        if hash(&bytes) != source.raw.content_digest || sha256_bytes(&bytes) != *source.raw.source_sha256.as_bytes() {
            return None;
        }
        Some(self.matches(&bytes, record.provenance.get("coordinate")?, record.fact.raw_token(),
            selected.comparison.filed_barrels).unwrap_or(false))
    }

    fn matches(&self, bytes: &[u8], coord: &JsonValue, raw_token: &str, filed: Rational) -> Option<bool> {
        let table = decode_dbf(bytes, None).ok()?;
        let index = |key| usize::try_from(unsigned(get(coord, key).ok()?).ok()?).ok();
        let record = table.record(index("record_index")?)?;
        if record.deleted() || field(coord, "kind").ok()? != "dbf" || field(coord, "table").ok()? != "f6_annual_cost_serv"
            || !field(coord, "field").ok()?.eq_ignore_ascii_case(&self.current) { return Some(false); }
        let column = |name: &str| table.fields().iter().position(|f| f.name.eq_ignore_ascii_case(name));
        let current = column(&self.current)?;
        let cell = record.cell(current).ok()??;
        let range = |key, start: usize, size: usize| -> Option<bool> {
            let [first, last] = array(get(coord, key).ok()?, 2).ok()? else { return None; };
            Some(unsigned(first).ok()? == u64::try_from(start).ok()?
                && unsigned(last).ok()? == u64::try_from(start.checked_add(size)?).ok()?)
        };
        if !range("record_range", record.byte_offset(), record.raw_bytes().len())?
            || !range("byte_range", cell.byte_offset, cell.raw.len())?
            || index("field_index")? != current || cell.raw != raw_token.as_bytes() { return Some(false); }
        let number = |value: DbfValue<'_>| match value {
            DbfValue::Decimal(raw) => Rational::from_decimal(raw.coefficient, raw.scale).ok(),
            _ => None,
        };
        for (name, expected) in [(&self.respondent, 286), (&self.year, 2020), (&self.row, 110)] {
            let value = record.cell(column(name)?).ok()??.value;
            if number(value)? != Rational::from_integer(expected) { return Some(false); }
        }
        Some(number(cell.value)? == filed)
    }
}
