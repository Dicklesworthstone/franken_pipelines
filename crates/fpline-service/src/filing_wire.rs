//! Typed wire projection after the FilingFact disclosure guard has succeeded.

use std::collections::BTreeMap;

use fpline_claim::{
    FilingAccuracy, FilingDateSupport, FilingDimensionValue, FilingForm, FilingLocator,
    FilingPeriod, FilingQName, FilingRespondent, FilingValueView, FilingVintage, LegalStatus,
};
use fpline_core::Digest;
use fpline_envelope::JsonValue;
use fpline_filing::{
    admission::{ExtractionCoordinate, PeriodConvention},
    mapping::MemberRole,
};
use fpline_time::AvailabilityTime;

use crate::filing_store::StoredFilingView;

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.to_owned(), value)).collect())
}
fn optional(value: Option<&str>) -> JsonValue { value.map_or(JsonValue::Null, JsonValue::string) }
fn integer(value: i64) -> JsonValue { JsonValue::Number(value.to_string()) }
fn bytes(value: &[u8; 32]) -> JsonValue { JsonValue::string(Digest::from_bytes(*value).to_hex()) }
fn range(value: &std::ops::Range<usize>) -> JsonValue {
    object([("start", JsonValue::unsigned(value.start as u64)), ("end", JsonValue::unsigned(value.end as u64))])
}
fn name(value: &FilingQName) -> JsonValue {
    object([("namespace", JsonValue::string(&value.namespace)), ("local_name", JsonValue::string(&value.local_name))])
}
pub(crate) fn form(value: &FilingForm) -> JsonValue {
    JsonValue::string(match value {
        FilingForm::Form2 => "FORM-2", FilingForm::Form2A => "FORM-2A",
        FilingForm::Form3Q => "FORM-3Q", FilingForm::Form6 => "FORM-6", FilingForm::Form6Q => "FORM-6Q",
        FilingForm::Cer(id) | FilingForm::Other(id) => id.as_str(),
    })
}
pub(crate) fn vintage(value: FilingVintage) -> JsonValue {
    let (kind, revision) = match value {
        FilingVintage::OriginallyFiled => ("originally_filed", JsonValue::Null),
        FilingVintage::Amended(revision) => ("amended", JsonValue::unsigned(u64::from(revision))),
        FilingVintage::Resubmitted(revision) => ("resubmitted", JsonValue::unsigned(u64::from(revision))),
    };
    object([("kind", JsonValue::string(kind)), ("revision", revision)])
}
pub(crate) fn locator(value: &FilingLocator) -> JsonValue {
    match value {
        FilingLocator::PageLine { page, line, column } => object([
            ("kind", JsonValue::string("page_line")), ("page", JsonValue::string(page)),
            ("line", JsonValue::string(line)), ("column", optional(column.as_deref())),
        ]),
        FilingLocator::Xbrl { element, context, dimensions }
        | FilingLocator::XbrlText { element, context, dimensions, .. } => {
            let mut fields = BTreeMap::from([
                ("kind".into(), JsonValue::string("xbrl")),
                ("element".into(), name(element)), ("context".into(), JsonValue::string(context)),
                ("dimensions".into(), JsonValue::Array(dimensions.iter().map(|(axis, value)| object([
                    ("axis", name(axis)), ("member", match value {
                        FilingDimensionValue::Explicit(value) => object([
                            ("kind", JsonValue::string("explicit")), ("name", name(value)),
                        ]),
                        FilingDimensionValue::Typed(value) => object([
                            ("kind", JsonValue::string("typed")), ("value", JsonValue::string(value)),
                        ]),
                    }),
                ])).collect())),
            ]);
            if let FilingLocator::XbrlText { language, .. } = value {
                fields.insert("language".into(), JsonValue::string(language));
            }
            JsonValue::Object(fields)
        }
    }
}

fn accuracy(value: &FilingAccuracy) -> JsonValue {
    object([("attribute", JsonValue::string(value.attribute())), ("raw", JsonValue::string(value.raw()))])
}

/// Never coerce missing/nil, text or calendar support into a numeric value.
pub(crate) fn filing_value(value: &FilingValueView) -> JsonValue {
    let mut result = BTreeMap::new();
    match value {
        FilingValueView::Quantity { quantity, unit, basis } => {
            result.insert("kind".into(), JsonValue::string("quantity"));
            result.insert("mantissa".into(), JsonValue::string(quantity.mantissa.to_string()));
            result.insert("scale".into(), JsonValue::unsigned(u64::from(quantity.scale)));
            result.insert("source_scale".into(), JsonValue::unsigned(u64::from(quantity.source_scale)));
            result.insert("reporting_scale".into(), JsonValue::unsigned(u64::from(quantity.reporting_scale)));
            result.insert("unit".into(), JsonValue::string(unit));
            result.insert("basis".into(), JsonValue::string(basis.id().as_str()));
        }
        FilingValueView::ReportedQuantity { quantity, unit, basis, accuracy: source_accuracy } => {
            result.insert("kind".into(), JsonValue::string("reported_quantity"));
            result.insert("mantissa".into(), JsonValue::string(quantity.mantissa.to_string()));
            result.insert("scale".into(), JsonValue::unsigned(u64::from(quantity.scale)));
            result.insert("source_scale".into(), JsonValue::unsigned(u64::from(quantity.source_scale)));
            result.insert("unit".into(), JsonValue::string(unit));
            result.insert("basis".into(), JsonValue::string(basis.id().as_str()));
            result.insert("accuracy".into(), accuracy(source_accuracy));
        }
        FilingValueView::Money(amount) => {
            result.insert("kind".into(), JsonValue::string("money"));
            result.insert("minor".into(), JsonValue::string(amount.minor().to_string()));
            result.insert("currency".into(), JsonValue::string(amount.ccy().code()));
            result.insert("currency_minor_scale".into(), JsonValue::unsigned(u64::from(amount.ccy().minor_scale())));
            result.insert("scale".into(), JsonValue::unsigned(u64::from(amount.wire_scale())));
            result.insert("source_scale".into(), JsonValue::unsigned(u64::from(amount.source_scale())));
            result.insert("reporting_scale".into(), JsonValue::unsigned(u64::from(amount.reporting_scale())));
        }
        FilingValueView::ReportedMoney { amount, accuracy: source_accuracy } => {
            result.insert("kind".into(), JsonValue::string("reported_money"));
            result.insert("minor".into(), JsonValue::string(amount.minor.to_string()));
            result.insert("currency".into(), JsonValue::string(amount.currency.code()));
            result.insert("currency_minor_scale".into(), JsonValue::unsigned(u64::from(amount.currency.minor_scale())));
            result.insert("scale".into(), JsonValue::unsigned(u64::from(amount.scale)));
            result.insert("source_scale".into(), JsonValue::unsigned(u64::from(amount.source_scale)));
            result.insert("accuracy".into(), accuracy(source_accuracy));
        }
        FilingValueView::Nil { reason } | FilingValueView::Withdrawn { reason } => {
            result.insert("kind".into(), JsonValue::string(if matches!(value, FilingValueView::Nil { .. }) { "nil" } else { "withdrawn" }));
            result.insert("reason".into(), JsonValue::string(reason.as_str()));
        }
        FilingValueView::Text(text) => {
            result.insert("kind".into(), JsonValue::string("text"));
            result.insert("text".into(), JsonValue::string(text));
        }
        FilingValueView::DateSupport(support) => {
            result.insert("kind".into(), JsonValue::string("date_support"));
            result.insert("support".into(), match support {
                FilingDateSupport::Single(date) => object([
                    ("kind", JsonValue::string("single")), ("date", JsonValue::string(date.to_string())),
                ]),
                FilingDateSupport::List(dates) => object([
                    ("kind", JsonValue::string("list")),
                    ("dates", JsonValue::Array(dates.iter().map(|date| JsonValue::string(date.to_string())).collect())),
                ]),
                FilingDateSupport::InclusiveRange { start, end } => object([
                    ("kind", JsonValue::string("inclusive_range")),
                    ("start", JsonValue::string(start.to_string())), ("end", JsonValue::string(end.to_string())),
                ]),
            });
        }
    }
    JsonValue::Object(result)
}

pub(crate) fn publication_time(time: AvailabilityTime) -> JsonValue {
    match time {
        AvailabilityTime::Unknown => JsonValue::Null,
        AvailabilityTime::Supported(time) => object([
            ("earliest_unix_seconds", integer(time.earliest().unix_seconds())),
            ("latest_unix_seconds", integer(time.latest().unix_seconds())),
        ]),
    }
}

pub(crate) fn filing_view(view: &StoredFilingView, policy_epoch: u64, policy_digest: Digest) -> BTreeMap<String, JsonValue> {
    let fact = &view.fact;
    let cell = &fact.key().cell;
    let provenance = &view.provenance;
    let (respondent_kind, respondent) = match &cell.respondent {
        FilingRespondent::Cid(cid) => ("cid", JsonValue::string(cid.as_str())),
        FilingRespondent::Opid(opid) => ("opid", JsonValue::unsigned(u64::from(*opid))),
    };
    let period = match cell.period {
        FilingPeriod::Instant(time) => object([
            ("kind", JsonValue::string("instant")), ("unix_seconds", integer(time.unix_seconds())),
        ]),
        FilingPeriod::Duration(interval) => object([
            ("kind", JsonValue::string("duration")), ("start_unix_seconds", integer(interval.start().unix_seconds())),
            ("end_unix_seconds", integer(interval.end().unix_seconds())), ("end_exclusive", JsonValue::Bool(true)),
        ]),
    };
    BTreeMap::from([
        ("visibility".into(), JsonValue::string("visible")),
        ("record_kind".into(), JsonValue::string("source_extracted_filing")),
        ("fact_id".into(), JsonValue::string(fact.id().as_str())),
        ("fact_digest".into(), JsonValue::string(fact.digest().to_hex())),
        ("world".into(), JsonValue::string(fact.world().to_string())),
        ("filing_id".into(), JsonValue::string(fact.filing_id().as_str())),
        ("filing_act".into(), JsonValue::string(fact.filing_act().to_string())),
        ("filing_status".into(), JsonValue::string(if fact.filing_status() == LegalStatus::Filed { "filed" } else { "superseded" })),
        ("respondent".into(), object([("kind", JsonValue::string(respondent_kind)), ("id", respondent)])),
        ("form_kind".into(), form(&cell.form)), ("period".into(), period),
        ("locator".into(), locator(&cell.locator)), ("issuer_vintage".into(), vintage(fact.key().vintage)),
        ("value".into(), filing_value(fact.value())), ("raw_token".into(), JsonValue::string(fact.raw_token())),
        ("source_sha256".into(), bytes(fact.source_sha256().as_bytes())),
        ("publication_time".into(), publication_time(fact.publication_time())),
        ("supersedes_extraction".into(), fact.supersedes_extraction().map_or(JsonValue::Null, |id| JsonValue::string(id.as_str()))),
        ("cell_fil_seq".into(), JsonValue::unsigned(view.committed.seq)),
        ("vintage".into(), JsonValue::unsigned(view.committed.seq)),
        ("cell_src_seq".into(), JsonValue::unsigned(view.capture.seq)),
        ("source_cas_digest".into(), JsonValue::string(view.raw_cas_root.to_hex())),
        ("fact_cas_digest".into(), JsonValue::string(view.fact_cas_root.to_hex())),
        ("admission_cas_digest".into(), JsonValue::string(view.admission_cas_root.to_hex())),
        ("filing_act_cas_digest".into(), JsonValue::string(view.act_cas_root.to_hex())),
        ("availability_witness_cas_digest".into(), JsonValue::string(view.witness_cas_root.to_hex())),
        ("served_from".into(), JsonValue::string("verified_extraction_archive")),
        ("disclosure_policy_epoch".into(), JsonValue::unsigned(policy_epoch)),
        ("disclosure_policy_digest".into(), JsonValue::string(policy_digest.to_hex())),
        ("extraction".into(), extraction(provenance)),
    ])
}

pub(crate) fn extraction(provenance: &fpline_filing::admission::ExtractionProvenance) -> JsonValue {
    let coordinate = match &provenance.coordinate {
        ExtractionCoordinate::Xbrl { locator, context, unit_ref, decimals, precision } => object([
            ("kind", JsonValue::string("xbrl")), ("element_path", JsonValue::string(&locator.element_path)),
            ("byte_range", range(&locator.byte_range)), ("node_index", JsonValue::unsigned(locator.node_index as u64)),
            ("context", JsonValue::string(context)), ("unit_ref", optional(unit_ref.as_deref())),
            ("decimals", optional(decimals.as_deref())), ("precision", optional(precision.as_deref())),
        ]),
        ExtractionCoordinate::Dbf { table, record_index, record_byte_range, field_index,
            field_name, byte_range, declared_decimal_count, memo_sha256 } => object([
            ("kind", JsonValue::string("dbf")), ("table", JsonValue::string(table)),
            ("record_index", JsonValue::unsigned(*record_index as u64)), ("record_byte_range", range(record_byte_range)),
            ("field_index", JsonValue::unsigned(*field_index as u64)), ("field_name", JsonValue::string(field_name)),
            ("byte_range", range(byte_range)), ("declared_decimal_count", JsonValue::unsigned(u64::from(*declared_decimal_count))),
            ("memo_sha256", memo_sha256.as_ref().map_or(JsonValue::Null, bytes)),
        ]),
    };
    let convention = match provenance.period_convention {
        PeriodConvention::RequireTimezone => object([("kind", JsonValue::string("require_timezone"))]),
        PeriodConvention::FixedOffset { minutes_east_of_utc, authority } => object([
            ("kind", JsonValue::string("fixed_offset")), ("minutes_east_of_utc", integer(i64::from(minutes_east_of_utc))),
            ("authority_sha256", bytes(authority.as_bytes())),
        ]),
    };
    object([
        ("parser", JsonValue::string(provenance.parser.parser.as_str())),
        ("parser_version", JsonValue::string(provenance.parser.parser_version.as_str())),
        ("mapping_sha256", bytes(&provenance.mapping_sha256)),
        ("mapping_authority", JsonValue::string(&provenance.mapping_authority)),
        ("mapping_effective_on", provenance.mapping_effective_on.map_or(JsonValue::Null, |date| JsonValue::string(date.to_string()))),
        ("rule_id", JsonValue::string(&provenance.rule_id)),
        ("schedule", object([
            ("form", form(&provenance.address.form)), ("page", JsonValue::string(&provenance.address.page)),
            ("line", JsonValue::string(&provenance.address.line)), ("column", JsonValue::string(&provenance.address.column)),
        ])),
        ("member_role", JsonValue::string(match provenance.member_role {
            MemberRole::Reported => "reported", MemberRole::Member => "member", MemberRole::Total => "total",
        })),
        ("coordinate", coordinate), ("period_convention", convention),
        ("respondent_authority_sha256", provenance.respondent_authority.map_or(JsonValue::Null, |sha| bytes(sha.as_bytes()))),
        ("attributes", JsonValue::Object(provenance.attributes.iter().map(|(key, value)| (key.clone(), JsonValue::string(value))).collect())),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use fpline_claim::{FilingMoney, ScopeId};
    use fpline_envelope::json;
    use fpline_money::Ccy;
    use fpline_time::CivilDate;

    #[test]
    fn nil_and_withdrawn_do_not_acquire_numeric_payloads() {
        for value in [
            FilingValueView::Nil { reason: ScopeId::parse("xbrl-blank").unwrap() },
            FilingValueView::Withdrawn { reason: ScopeId::parse("withdrawal").unwrap() },
        ] {
            let wire = filing_value(&value);
            assert!(wire.get("mantissa").is_none());
            assert!(wire.get("minor").is_none());
            assert!(wire.get("reason").is_some());
            assert_eq!(json::parse(&json::encode(&wire).unwrap()).unwrap(), wire);
        }
    }

    #[test]
    fn large_reported_money_preserves_signed_accuracy_and_lexical_scale() {
        let value = FilingValueView::ReportedMoney {
            amount: FilingMoney { currency: Ccy::Usd, minor: i128::MIN, scale: 2, source_scale: 4 },
            accuracy: FilingAccuracy::from_xbrl(Some(" -3 "), None).unwrap(),
        };
        let wire = filing_value(&value);
        assert_eq!(wire.get("minor").and_then(JsonValue::as_str), Some(i128::MIN.to_string().as_str()));
        assert_eq!(wire.get("accuracy").unwrap().get("raw").and_then(JsonValue::as_str), Some(" -3 "));
        assert_eq!(wire.get("source_scale"), Some(&JsonValue::unsigned(4)));
        assert!(wire.get("reporting_scale").is_none());
        assert_eq!(json::parse(&json::encode(&wire).unwrap()).unwrap(), wire);
    }

    #[test]
    fn source_date_lists_keep_order_repetition_and_gaps() {
        let first = CivilDate::new(2025, 1, 1).unwrap();
        let last = CivilDate::new(2025, 3, 31).unwrap();
        let wire = filing_value(&FilingValueView::DateSupport(FilingDateSupport::List(vec![last, first, last])));
        let support = wire.get("support").unwrap();
        assert_eq!(support.get("kind").and_then(JsonValue::as_str), Some("list"));
        assert_eq!(support.get("dates"), Some(&JsonValue::Array(vec![
            JsonValue::string("2025-03-31"), JsonValue::string("2025-01-01"), JsonValue::string("2025-03-31"),
        ])));
        assert!(support.get("start").is_none());
        assert!(support.get("end").is_none());
    }
}
