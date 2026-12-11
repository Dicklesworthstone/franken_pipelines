//! Complete six-year issuer reconciliation evidence after current source guards.
//! Arithmetic comes from the shared BD-080 engine; this layer only serializes
//! its exact results and the original selected source and filing coordinates.
use std::collections::{BTreeMap, BTreeSet};

use fpline_claim::{FilingAdmission, FilingPeriod, ViewContext};
use fpline_core::{Digest, hash::hash};
use fpline_envelope::{JsonValue, json};
use fpline_harvest::cer::{CerMonthlySeriesKey, CerOilRow, CerPublication};
use fpline_ledger::ContextRef;
use fpline_regscreen::keystone::{AnnualReconciliation, InterstateLine, Product};
use fpline_time::{AvailabilityTime, Month, TimeInterval};
use fpline_units::{BasisDefinition, BasisRow, LiqBasis, Rational};

use crate::keystone_inputs::{KeystoneCaptureEvidence, KeystoneInput, KeystoneYearSpec, ResolvedKeystone};

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.into(), value)).collect())
}
fn text(value: impl ToString) -> JsonValue { JsonValue::string(value.to_string()) }
fn number(value: impl ToString) -> JsonValue { JsonValue::Number(value.to_string()) }
fn ratio(value: Rational) -> JsonValue { text(format!("{}/{}", value.numerator(), value.denominator())) }
fn reference(value: ContextRef) -> JsonValue { object([
    ("context", text(value.context.as_str())), ("seq", number(value.seq)), ("digest", text(value.digest)),
]) }
fn interval(value: TimeInterval) -> JsonValue { object([
    ("start_unix_seconds", number(value.start().unix_seconds())),
    ("end_unix_seconds", number(value.end().unix_seconds())), ("end_exclusive", JsonValue::Bool(true)),
]) }
fn availability(value: AvailabilityTime) -> JsonValue {
    match value {
        AvailabilityTime::Unknown => object([("state", text("unknown"))]),
        AvailabilityTime::Supported(value) => object([
            ("state", text("supported")), ("earliest_unix_seconds", number(value.earliest().unix_seconds())),
            ("latest_unix_seconds", number(value.latest().unix_seconds())),
        ]),
    }
}
fn month(value: Month) -> JsonValue { object([("year", number(value.year())), ("month", number(value.month()))]) }
fn product(value: Product) -> &'static str { match value { Product::Heavy => "heavy", Product::Light => "light" } }
fn key(value: &CerMonthlySeriesKey) -> JsonValue { object([
    ("company", text(&value.company)), ("pipeline", text(&value.pipeline)), ("point", text(&value.point)),
    ("direction", value.direction.as_ref().map_or(JsonValue::Null, text)),
    ("trade_type", value.trade_type.as_ref().map_or(JsonValue::Null, text)),
    ("commodity", value.commodity.as_ref().map_or(JsonValue::Null, text)),
    ("product", value.product.as_ref().map_or(JsonValue::Null, text)),
    ("service", value.service.as_ref().map_or(JsonValue::Null, text)),
]) }
fn admission(value: &FilingAdmission) -> Option<JsonValue> { Some(object([
    ("sequence", number(value.sequence)), ("ordinal", number(value.ordinal)),
    ("available_to_decider", availability(value.available_to_decider)), ("witness", text(value.witness)),
    ("fingerprint", text(value.fingerprint().ok()?)),
])) }
fn basis(value: &BasisRow) -> Option<JsonValue> {
    let BasisDefinition::Liquid(liquid) = value.definition() else { return None; };
    Some(object([
        ("id", text(value.id().as_str())), ("unit", text(value.unit().symbol())),
        ("liquid", text(match liquid {
            LiqBasis::Gsv60F => "gsv60f", LiqBasis::Nsv60F => "nsv60f", LiqBasis::Gsv15C => "gsv15c",
            LiqBasis::Nsv15C => "nsv15c", LiqBasis::Observed => "observed",
        })),
        ("source_reference", text(value.source().reference())), ("source_digest", text(value.source().digest())),
    ]))
}
fn coordinate(value: &InterstateLine) -> JsonValue {
    match value {
        InterstateLine::LegacyDbf { table, respondent, row, column } => object([
            ("kind", text("legacy_dbf")), ("table", text(table)), ("respondent", number(respondent)),
            ("row", number(row)), ("column", text(column)),
        ]),
        InterstateLine::Xbrl { taxonomy_namespace } => object([
            ("kind", text("xbrl")), ("taxonomy_namespace", text(taxonomy_namespace)),
            ("element", text("NumberOfBarrelsReceivedAndDeliveredOutInterstate")),
        ]),
    }
}
fn publication(value: &CerPublication) -> JsonValue { object([
    ("revision", number(value.revision)), ("source_sha256", text(value.source_sha256.to_hex())),
    ("publication", availability(AvailabilityTime::Supported(value.publication))),
    ("publication_source_sha256", text(value.publication_source.to_hex())),
]) }
fn capture(value: &KeystoneCaptureEvidence) -> JsonValue { object([
    ("source_key", text(&value.source_key)), ("endpoint", text(&value.endpoint)),
    ("source_sha256", text(value.source_sha256.to_hex())), ("cas_root", text(value.cas_root)),
    ("content_digest", text(value.content_digest)), ("committed", reference(value.committed)),
    ("evidence_refs", JsonValue::Array(value.refs.iter().copied().map(reference).collect())),
    ("retrieved_at_unix_seconds", number(value.retrieved_at.unix_seconds())), ("revision", number(value.revision)),
    ("revision_source_sha256", text(value.revision_source.to_hex())), ("publication", availability(value.publication)),
    ("publication_source_sha256", text(value.publication_source.to_hex())),
]) }

fn source_row(row: &CerOilRow, spec: &KeystoneYearSpec, resolved: &ResolvedKeystone) -> Option<JsonValue> {
    let product = if row.key == spec.heavy_key { Product::Heavy }
        else if row.key == spec.light_key { Product::Light } else { return None; };
    let field = row.fields.get("Throughput (1000 m3/d)")?;
    Some(object([
        ("period", month(row.month)), ("reported_date", text(row.date)), ("product", text(product_name(product))),
        ("record", number(row.record)), ("locator", text(&row.locator)),
        ("source_sha256", text(resolved.series.capture().source_sha256.to_hex())),
        ("raw_token", text(&field.raw_token)), ("source_text", text(&field.value)),
        ("byte_range", object([("start", number(field.span.start)), ("end", number(field.span.end))])),
        ("reported_daily_rate_exact", row.throughput.as_ref().map_or(JsonValue::Null, |value| ratio(value.value()))),
        ("source_unit", text("1000 m3/d")),
        ("first_publication", resolved.series.first_publication(&row.key, row.month).map_or(JsonValue::Null, publication)),
    ]))
}
fn product_name(value: Product) -> &'static str { product(value) }

fn result(value: &AnnualReconciliation, evidence: &mut BTreeSet<Digest>, witnesses: &mut BTreeSet<Digest>) -> Option<JsonValue> {
    let comparison = &value.comparison;
    let selected = &value.filing;
    evidence.extend([selected.selection_digest(), selected.admission_witness(), comparison.snapshot.fingerprint()]);
    evidence.extend(selected.revision_witnesses().iter().copied());
    evidence.extend(selected.order_witness());
    witnesses.extend([value.binding.admission.witness, value.cer_admission.witness]);
    let (abs_numerator, abs_denominator) = comparison.absolute_relative_residual();
    Some(object([
        ("state", text(if comparison.within_one_percent { "consistent" } else { "issuer_discrepancy" })),
        ("within_one_percent", JsonValue::Bool(comparison.within_one_percent)),
        ("cubic_metres_exact", ratio(comparison.cubic_metres)),
        ("cubic_metres_per_barrel_exact", ratio(comparison.cubic_metres_per_barrel)),
        ("cer_barrels_exact", ratio(comparison.cer_barrels)), ("filed_barrels_exact", ratio(comparison.filed_barrels)),
        ("signed_relative_residual_exact", ratio(comparison.signed_relative_residual)),
        ("abs_relative_residual_exact", text(format!("{abs_numerator}/{abs_denominator}"))),
        ("snapshot_fingerprint", text(comparison.snapshot.fingerprint())),
        ("snapshot_receipt", text(comparison.snapshot.spec().receipt.as_str())),
        ("snapshot_receipt_digest", text(comparison.snapshot.spec().receipt_digest)),
        ("filing_selection", object([
            ("fact_id", text(selected.fact().id().as_str())), ("filing_id", text(selected.fact().filing_id().as_str())),
            ("source_sha256", text(selected.fact().source_sha256().to_hex())),
            ("issuer_vintage", crate::filing_wire::vintage(selected.fact().key().vintage)),
            ("selection_digest", text(selected.selection_digest())), ("admission_witness", text(selected.admission_witness())),
            ("revision_witnesses", JsonValue::Array(selected.revision_witnesses().iter().map(text).collect())),
            ("order_witness", selected.order_witness().map_or(JsonValue::Null, text)),
            ("material_sources", JsonValue::Array(selected.material_source_sha256s().iter().map(|source| text(source.to_hex())).collect())),
        ])),
        ("binding", object([
            ("mapping_source_sha256", text(value.binding.raw_mapping_sha256.to_hex())),
            ("published_company", text(&value.binding.published_company)), ("coordinate", coordinate(&value.binding.coordinate)),
            ("owner_admission", admission(&value.binding.admission)?), ("cer_admission", admission(&value.cer_admission)?),
            ("filed_basis", basis(&value.binding.filed_basis)?),
        ])),
        ("integrated_rows", JsonValue::Array(comparison.rows.iter().map(|row| object([
            ("period", month(row.source.period)), ("product", text(product(row.source.product))),
            ("record", number(row.source.record)), ("calendar_days", number(row.calendar_days)),
            ("exact_decimal_input", text(&row.source.daily_token)), ("cubic_metres_exact", ratio(row.cubic_metres)),
        ])).collect())),
    ]))
}

pub(crate) fn keystone_data(
    input: &KeystoneInput, resolved: &ResolvedKeystone, focus_year: i32, context: &ViewContext<'_>,
) -> Option<(BTreeMap<String, JsonValue>, Option<u16>)> {
    if resolved.years.keys().copied().ne(2020..=2025) || !(2020..=2025).contains(&focus_year) { return None; }
    let declaration = input.fingerprint().ok()?;
    let mut evidence = BTreeSet::from([declaration, resolved.series.fingerprint()]);
    if let Some(decision) = resolved.series.decision() { evidence.insert(decision.catalog.digest); }
    let mut witnesses = resolved.series.material_witnesses().clone();
    witnesses.insert(input.spec.admission.witness);
    let mut complete = 0_u64;
    let mut consistent = 0_u64;
    let mut observed = 0_usize;
    let mut missing = 0_usize;
    let mut refusal = None;
    let mut years = Vec::new();
    for (year, annual) in &resolved.years {
        let spec = input.spec.years.get(year)?;
        observed = observed.checked_add(annual.observed_rows)?;
        missing = missing.checked_add(annual.missing_months.len())?;
        let result = match &annual.result {
            Ok(value) => {
                complete += 1;
                consistent += u64::from(value.comparison.within_one_percent);
                result(value, &mut evidence, &mut witnesses)?
            },
            Err(error) => {
                let code = error.refusal_code().unwrap_or(201);
                refusal.get_or_insert(code);
                object([("state", text("refused")), ("reason", text(error)), ("refusal_code", number(code))])
            },
        };
        let rows = resolved.series.rows().iter().filter(|row| row.month.year() == *year
            && (row.key == spec.heavy_key || row.key == spec.light_key))
            .map(|row| source_row(row, spec, resolved)).collect::<Option<Vec<_>>>()?;
        let selector = spec.filing.as_ref().map(crate::fuel_inputs::codec::selector).transpose().ok()?
            .unwrap_or(JsonValue::Null);
        years.push(object([
            ("year", number(year)), ("period", interval(annual.period)),
            ("required_months", number(12)), ("required_product_months", number(24)),
            ("observed_product_months", number(annual.observed_rows)),
            ("missing_product_months", JsonValue::Array(annual.missing_months.iter().map(|(at, value)|
                object([("period", month(*at)), ("product", text(product(*value)))])).collect())),
            ("heavy_series_key", key(&spec.heavy_key)), ("light_series_key", key(&spec.light_key)),
            ("filing_selector", selector), ("coordinate", coordinate(&spec.coordinate)),
            ("source_rows", JsonValue::Array(rows)), ("result", result),
        ]));
    }
    let facts = resolved.sources.values().map(|source| {
        let period = match source.fact.key().cell.period {
            FilingPeriod::Duration(period) => interval(period),
            FilingPeriod::Instant(at) => object([("instant_unix_seconds", number(at.unix_seconds()))]),
        };
        object([
            ("fact_id", text(source.fact.id().as_str())), ("fact_digest", text(source.fact.digest())),
            ("filing_id", text(source.fact.filing_id().as_str())), ("filing_act", text(source.fact.filing_act())),
            ("source_sha256", text(source.fact.source_sha256().to_hex())),
            ("issuer_vintage", crate::filing_wire::vintage(source.fact.key().vintage)),
            ("period", period), ("locator", crate::filing_wire::locator(&source.fact.key().cell.locator)),
            ("value", crate::filing_wire::filing_value(source.fact.value())), ("raw_token", text(source.fact.raw_token())),
            ("committed", reference(source.committed)), ("provenance", source.provenance.clone()),
        ])
    }).collect();
    let series = &resolved.series;
    let selected = series.capture();
    let state = if refusal.is_some() { "refused" } else if consistent < 6 { "issuer_discrepancy" } else { "consistent" };
    let mut data = BTreeMap::from([
        ("recipe".into(), text("keystone")), ("source_evidence_schema".into(), text(crate::keystone_compute::SOURCE_SCHEMA)),
        ("engine".into(), text("fpline-regscreen::keystone::reconcile_year")), ("purpose".into(), text("reported-arithmetic")),
        ("status".into(), text("screen-only")), ("state".into(), text(state)), ("company_id".into(), text("C001060")),
        ("year".into(), number(focus_year)), ("assured".into(), JsonValue::Bool(false)),
        ("slot_promoted".into(), JsonValue::Bool(false)), ("known_answer_qualified".into(), JsonValue::Bool(false)),
        ("evidence_class".into(), text("issuer-reconciliation")), ("mapping_authority".into(), text("owner-declared")),
        ("all_within_one_percent".into(), JsonValue::Bool(complete == 6 && consistent == 6)),
        ("declaration_digest".into(), text(declaration)), ("mapping_source_sha256".into(), text(input.spec.mapping_source.to_hex())),
        ("filed_basis".into(), basis(&input.spec.filed_basis)?),
        ("reporting_utc_offset_seconds".into(), number(input.spec.reporting_utc_offset_seconds)),
        ("input_anchor".into(), text(resolved.cut.anchor().as_str())),
        ("input_anchor_digest".into(), text(resolved.input_anchor_digest)),
        ("cell_fil_seq".into(), number(resolved.cut.sequence())),
        ("decision_unix_seconds".into(), number(resolved.cut.at().unix_seconds())), ("vintage".into(), text("latest-at-cut")),
        ("denominators".into(), object([
            ("required_years", number(6)), ("complete_years", number(complete)), ("consistent_years", number(consistent)),
            ("issuer_discrepancy_years", number(complete - consistent)), ("refused_years", number(6 - complete)),
            ("required_product_months", number(144)), ("observed_product_months", number(observed)),
            ("missing_product_months", number(missing)),
        ])),
        ("years".into(), JsonValue::Array(years)), ("filing_inputs".into(), JsonValue::Array(facts)),
        ("provenance".into(), object([
            ("series_selection_digest", text(series.fingerprint())), ("schema_id", text(series.schema().id().as_str())),
            ("schema_source_sha256", text(series.schema().source().to_hex())), ("schema_fingerprint", text(series.schema().fingerprint())),
            ("selected_source_sha256", text(selected.source_sha256.to_hex())), ("selected_revision", number(selected.revision)),
            ("selected_publication", availability(selected.publication)),
            ("selected_publication_source_sha256", text(selected.publication_source.to_hex())),
            ("selected_revision_source_sha256", text(selected.revision_source.to_hex())),
            ("owner_admission", admission(&selected.admission)?),
            ("material_sources", JsonValue::Array(series.material_sources().iter().map(|source| text(source.to_hex())).collect())),
            ("captures", JsonValue::Array(resolved.captures.iter().map(capture).collect())),
            ("withdrawn_product_months", JsonValue::Array(series.withdrawn_months().iter().filter(|(key, at)| {
                input.spec.years.get(&at.year()).is_some_and(|spec| key == &spec.heavy_key || key == &spec.light_key)
            }).map(|(series_key, at)| object([("period", month(*at)), ("series_key", key(series_key))])).collect())),
        ])),
        ("evidence_refs".into(), JsonValue::Array(resolved.evidence_refs.iter().copied().map(reference).collect())),
        ("evidence_digests".into(), JsonValue::Array(evidence.into_iter().map(text).collect())),
        ("owner_interpretation_witnesses".into(), JsonValue::Array(witnesses.into_iter().map(text).collect())),
    ]);
    if let Some(decision) = series.decision() {
        let JsonValue::Object(provenance) = data.get_mut("provenance")? else { return None; };
        provenance.insert("throughput_decision".into(), object([
            ("catalog_epoch", number(decision.catalog.epoch)), ("catalog_digest", text(decision.catalog.digest)),
            ("expected_seconds", number(decision.expected_seconds)), ("tolerance_seconds", number(decision.tolerance_seconds)),
            ("required_product_months", number(decision.required_product_months)),
            ("complete_since", decision.complete_since.as_ref().map_or(JsonValue::Null, publication)),
        ]));
    }
    let digest = hash(&json::encode_object(&data).ok()?);
    data.insert("calculation_digest".into(), text(digest));
    data.insert("disclosure_policy_epoch".into(), number(context.policy.epoch()));
    data.insert("disclosure_policy_digest".into(), text(context.policy.digest()));
    Some((data, refusal))
}
