//! Complete bounded diagnostics from an already current-authorized comparison.
use std::collections::{BTreeMap, BTreeSet};

use fpline_core::{CanonicalF64, hash::sha256_bytes};
use fpline_envelope::JsonValue;
use fpline_ratebase::{
    capture::{AnswerComparison, AnswerUnit, CacheResidual, CapturedPercentileComparison, PercentileCohortComparison},
    comparison::Workpaper as Review,
    kahn::QuantileWitness,
    oracle::{ComparisonVerdict, NumericComparison, StructuralMismatch, WorkpaperConformanceView},
    workpaper::{WorkbookCell, WorkbookDecimal, WorkbookText, WorkpaperDisposition},
};
use fpline_units::Rational;

use crate::fuel_inputs::codec::atoms::{availability, cut, number, object, text};
use crate::harvest_store::VerifiedSourceInput;
use crate::workpaper_capture::WorkpaperKnownAnswer;
use crate::workpaper_resolve::WorkpaperResolved;

fn quoted_text(source_ref: String, lane: &str, value: &str) -> JsonValue {
    object([
        ("source_ref", text(source_ref)), ("lane", text(lane)),
        ("sha256", text(sha256_bytes(value.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect::<String>())),
        ("text", text(value)),
    ])
}

fn rational(value: Rational) -> JsonValue {
    text(format!("{}/{}", value.numerator(), value.denominator()))
}
fn float(value: CanonicalF64) -> JsonValue { number(value.get()) }
fn strings(values: &BTreeSet<String>) -> JsonValue {
    JsonValue::Array(values.iter().map(text).collect())
}
fn cell(value: &WorkbookCell) -> JsonValue {
    object([("sheet", text(value.sheet())), ("cell", text(value.a1()))])
}
fn token(value: &WorkbookText) -> JsonValue {
    object([("location", cell(value.cell())), ("raw", text(value.raw())), ("untrusted", JsonValue::Bool(true))])
}
fn decimal(value: &WorkbookDecimal) -> JsonValue {
    object([("location", cell(value.cell())), ("raw", text(value.raw())), ("exact", rational(value.value()))])
}
fn numeric(value: &NumericComparison) -> JsonValue {
    object([
        ("observed_pp", float(value.observed_pp())), ("expected_pp", rational(value.expected_pp())),
        ("signed_residual_pp", rational(value.residual_pp())), ("absolute_error_pp", rational(value.absolute_error_pp())),
        ("within_tolerance", JsonValue::Bool(value.within_tolerance())),
        ("observed_display_hundredths", number(value.observed_display().value)),
        ("expected_display_hundredths", number(value.expected_display().value)),
        ("display_matches", JsonValue::Bool(value.observed_display().value == value.expected_display().value)),
    ])
}
fn quantile(value: &QuantileWitness) -> JsonValue {
    object([
        ("lower_growth_exact", rational(value.lower())), ("upper_growth_exact", rational(value.upper())),
        ("interpolation_fraction_exact", rational(value.fraction())), ("value", float(value.value())),
        ("value_exact", value.exact_value().map_or(JsonValue::Null, rational)),
    ])
}
fn mismatch(value: &StructuralMismatch) -> JsonValue {
    let kind = match value {
        StructuralMismatch::WorkbookSource => "workbook_source", StructuralMismatch::WorkpaperContent => "workpaper_content",
        StructuralMismatch::EligibleCids { .. } => "eligible_cids", StructuralMismatch::RetainedCids { .. } => "retained_cids",
        StructuralMismatch::BaseWeights { .. } => "base_weights", StructuralMismatch::EndpointInputs => "endpoint_inputs",
    };
    let mut fields = BTreeMap::from([("kind".into(), text(kind))]);
    match value {
        StructuralMismatch::EligibleCids { missing, unexpected } | StructuralMismatch::RetainedCids { missing, unexpected } => {
            fields.insert("missing".into(), strings(missing)); fields.insert("unexpected".into(), strings(unexpected));
        }
        StructuralMismatch::BaseWeights { cids } => { fields.insert("cids".into(), strings(cids)); }
        _ => (),
    }
    JsonValue::Object(fields)
}
fn residual(value: CacheResidual) -> JsonValue {
    match value {
        CacheResidual::Exact(value) => object([("status", text("exact")), ("signed_residual", rational(value))]),
        CacheResidual::OutsideExactRange => object([("status", text("outside_exact_range")), ("signed_residual", JsonValue::Null)]),
    }
}
fn percentile(value: &CapturedPercentileComparison<'_>) -> JsonValue {
    let cohort = match &value.cohort {
        PercentileCohortComparison::MissingGrowthCells => object([("status", text("missing_growth_cells"))]),
        PercentileCohortComparison::UnsupportedRange => object([("status", text("unsupported_range"))]),
        PercentileCohortComparison::Compared { missing, unexpected } => object([
            ("status", text("compared")),
            ("missing", JsonValue::Array(missing.iter().map(cell).collect())),
            ("unexpected", JsonValue::Array(unexpected.iter().map(cell).collect())),
        ]),
    };
    object([
        ("formula", token(value.formula)), ("workbook", decimal(value.workbook)),
        ("calculated", quantile(value.calculated)), ("cache_residual", residual(value.signed_residual)),
        ("cohort", cohort), ("cohort_matches", JsonValue::Bool(value.cohort.matches())),
    ])
}

pub(crate) fn encode(input: &WorkpaperKnownAnswer, view: &WorkpaperConformanceView,
    sources: &[VerifiedSourceInput]) -> Option<WorkpaperResolved> {
    if sources.len() != 5 { return None; }
    let workpaper = view.workpaper();
    let receipt = workpaper.receipt();
    let report = view.report();
    let spec = workpaper.spec();
    let expected = report.oracle().spec();
    let replay = workpaper.compare_captured_outputs().ok()??;
    let independent = report.verdict() == ComparisonVerdict::WithinTolerance
        && report.numeric().is_some_and(|numeric| numeric.observed_display().value == numeric.expected_display().value);
    let conforms = independent && replay.agrees();
    let mut label = fpline_claim::Label::new([fpline_claim::Restriction::Internal]).ok()?;
    for source in sources { label = label.join(&source.restrictions.label).ok()?; }
    let lane = format!("label.{}", label.digest());
    let quoted = |role: &str, source: usize, location: &str, value: &str| quoted_text(
        format!("{}:{role}:{location}", input.sources[source].raw.source_sha256.to_hex()), &lane, value);
    let mut untrusted = vec![
        quoted("vintage", 1, "admission.vintage", &spec.vintage),
        quoted("ppi_series", 2, &format!("{}!{}", spec.ppi.series.cell().sheet(), spec.ppi.series.cell().a1()), spec.ppi.series.raw()),
        quoted("lower_percentile_formula", 2, &format!("{}!{}", spec.quantiles.lower_formula.cell().sheet(), spec.quantiles.lower_formula.cell().a1()), spec.quantiles.lower_formula.raw()),
        quoted("upper_percentile_formula", 2, &format!("{}!{}", spec.quantiles.upper_formula.cell().sheet(), spec.quantiles.upper_formula.cell().a1()), spec.quantiles.upper_formula.raw()),
    ];
    let mut data = BTreeMap::from([
        ("ka_id".into(), text("KA-RB-01")),
        ("oracle".into(), text(match input.review { Review::Nopr => "nopr", Review::Final => "final" })),
        ("accession".into(), text(&spec.accession)), ("vintage".into(), text(&spec.vintage)),
        ("conforms".into(), JsonValue::Bool(conforms)),
        ("independent_comparison_conforms".into(), JsonValue::Bool(independent)),
        ("known_answer_qualified".into(), JsonValue::Bool(false)),
        ("physical_workbook_verified".into(), JsonValue::Bool(false)),
        ("source_association".into(), text("owner_admitted_extracted_report")),
        ("qualification_boundary".into(), text("Comparison of owner-admitted extracted cells with separately captured expectations; physical XLSX extraction, independent filing lineage and gate qualification require their own evidence.")),
        ("original_cut".into(), cut(&input.cut)), ("source_context".into(), text("CELL-SRC")),
        ("publication_time".into(), availability(spec.publication_time)),
        ("workpaper_pin".into(), text(input.workpaper_pin)),
        ("actual_workpaper_pin".into(), text(workpaper.identity().content_digest)),
        ("oracle_pin".into(), text(input.oracle_pin)), ("oracle_sha256".into(), text(input.sources[4].raw.source_sha256.to_hex())),
        ("receipt_digest".into(), text(receipt.digest())), ("input_digest".into(), text(receipt.input_digest())),
        ("function_digest".into(), text(receipt.function_digest())),
        ("adapter_function_digest".into(), text(workpaper.function_digest())),
        ("comparison_fingerprint".into(), text(view.fingerprint())),
        ("eligible_count".into(), number(receipt.eligible_count())), ("retained_count".into(), number(receipt.retained_count())),
        ("base_year".into(), number(spec.base_year)), ("end_year".into(), number(spec.end_year)),
        ("differential_pp".into(), float(receipt.differential_pp())),
        ("published_display_pp".into(), text(input.review.published_display())),
        ("tolerance".into(), object([
            ("id", text(expected.tolerance.id().as_str())), ("absolute_pp", rational(expected.tolerance.value())),
            ("registry_source", text(expected.tolerance.registry_digest())),
        ])),
        ("numeric_comparison".into(), report.numeric().map_or(JsonValue::Null, numeric)),
        ("structural_mismatches".into(), JsonValue::Array(report.structural_mismatches().iter().map(mismatch).collect())),
    ]);
    let statistics = receipt.statistics();
    data.insert("statistics".into(), object([
        ("full_median", float(statistics.full_median)), ("trimmed_mean", float(statistics.trimmed_mean)),
        ("weighted_trimmed_mean", float(statistics.weighted_trimmed_mean)), ("diagnostic_band_median", float(statistics.band_median)),
        ("full_median_population", number(receipt.eligible_count())), ("mean_population", number(receipt.retained_count())),
    ]));
    let annualized = receipt.annualized();
    data.insert("annualized".into(), object([
        ("full_median", float(annualized.full_median)), ("trimmed_mean", float(annualized.trimmed_mean)),
        ("weighted_trimmed_mean", float(annualized.weighted_trimmed_mean)), ("mean", float(annualized.mean)),
        ("ppi", float(annualized.ppi)),
    ]));
    let factors = receipt.annualization_factors();
    data.insert("annualization_factors".into(), object([
        ("full_median", float(factors.full_median)), ("trimmed_mean", float(factors.trimmed_mean)),
        ("weighted_trimmed_mean", float(factors.weighted_trimmed_mean)), ("ppi", float(factors.ppi)),
    ]));
    data.insert("quantiles".into(), object([
        ("convention", text("type7_inclusive")), ("lower", quantile(receipt.lower_quantile())),
        ("upper", quantile(receipt.upper_quantile())), ("full_median", quantile(receipt.full_median())),
        ("diagnostic_band_median", quantile(receipt.band_median())),
    ]));
    data.insert("ppi".into(), object([
        ("series", token(&spec.ppi.series)), ("base", decimal(&spec.ppi.base)), ("end", decimal(&spec.ppi.end)),
        ("growth_exact", rational(receipt.ppi_growth())), ("annualized", float(annualized.ppi)),
    ]));
    data.insert("ppi_cell_vs_bls".into(), object([
        ("status", text("unavailable")), ("role", text("report_only")), ("affects_arithmetic", JsonValue::Bool(false)),
    ]));
    let admitted: BTreeMap<_, _> = spec.rows.iter().map(|row| (row.cid.raw(), row)).collect();
    let mut rows = Vec::with_capacity(receipt.eligible_count());
    for row in receipt.rows() {
        let operand = row.row();
        let located = admitted.get(operand.cid())?;
        let WorkpaperDisposition::Eligible { base, end } = &located.disposition else { return None; };
        rows.push(object([
            ("cid", text(operand.cid())), ("cid_cell", token(&located.cid)),
            ("base_cost", decimal(&base.cost)), ("end_cost", decimal(&end.cost)),
            ("base_barrel_miles", decimal(&base.barrel_miles)), ("end_barrel_miles", decimal(&end.barrel_miles)),
            ("base_weight_exact", rational(operand.base_barrel_miles())),
            ("growth_exact", rational(row.growth())), ("retained", JsonValue::Bool(row.retained())),
        ]));
    }
    data.insert("rows".into(), JsonValue::Array(rows));
    data.insert("eligible_cids".into(), JsonValue::Array(receipt.rows().iter().map(|row| text(row.row().cid())).collect()));
    data.insert("retained_cids".into(), JsonValue::Array(receipt.rows().iter().filter(|row| row.retained()).map(|row| text(row.row().cid())).collect()));
    data.insert("expected_eligible_cids".into(), JsonValue::Array(expected.expected_input.rows().iter().map(|row| text(row.cid())).collect()));
    data.insert("expected_retained_cids".into(), strings(&expected.retained_cids));
    let excluded = spec.rows.iter().filter_map(|row| {
        let WorkpaperDisposition::Excluded { reason, evidence } = &row.disposition else { return None; };
        untrusted.push(quoted("exclusion_reason", 1,
            &format!("{}!{}", reason.cell().sheet(), reason.cell().a1()), reason.raw()));
        Some(object([
            ("cid", token(&row.cid)), ("reason", token(reason)),
            ("source_addresses", JsonValue::Array(evidence.iter().map(|source| text(source.rights_source())).collect())),
        ]))
    }).collect();
    data.insert("exclusions".into(), JsonValue::Array(excluded));
    if let Some(first) = spec.rows.iter().find_map(|row| match &row.disposition {
        WorkpaperDisposition::Eligible { base, .. } => Some(&base.barrel_mile_basis), _ => None,
    }) {
        untrusted.push(quoted("barrel_mile_basis", 1, "admission.barrel_mile_basis.reference", first.source().reference()));
        data.insert("barrel_mile_basis".into(), object([
            ("id", text(first.id().as_str())), ("unit", text(first.unit().symbol())),
            ("reference", text(first.source().reference())), ("source_address", text(first.source().digest())),
        ]));
    }
    let answer_comparison = match &replay.answer_comparison {
        AnswerComparison::RetainedSetMismatch => object([("status", text("retained_set_mismatch"))]),
        AnswerComparison::MissingAnswerUnit => object([("status", text("missing_answer_unit"))]),
        AnswerComparison::Compared(value) => object([("status", text("compared")), ("numeric", numeric(value))]),
    };
    data.insert("captured_replay".into(), object([
        ("agrees", JsonValue::Bool(replay.agrees())), ("percentile_cohort_matches", JsonValue::Bool(replay.percentiles.cohort_matches())),
        ("fingerprint", text(replay.fingerprint)), ("report_blake3", text(replay.report_digest)),
        ("answer", decimal(replay.workbook_answer)),
        ("answer_unit", replay.answer_unit.map_or(JsonValue::Null, |unit| text(match unit {
            AnswerUnit::Fraction => "fraction", AnswerUnit::PercentagePoints => "percentage_points",
        }))),
        ("answer_comparison", answer_comparison),
        ("missing_retained", strings(&replay.missing)), ("unexpected_retained", strings(&replay.unexpected)),
        ("lower_percentile", percentile(&replay.percentiles.lower)), ("upper_percentile", percentile(&replay.percentiles.upper)),
        ("growth_cache_residuals", JsonValue::Array(replay.percentiles.growth.iter().map(|value| object([
            ("cid", text(value.cid)), ("workbook", decimal(value.workbook)),
            ("calculated_growth_exact", rational(value.calculated_growth)), ("cache_residual", residual(value.signed_residual)),
        ])).collect())),
    ]));
    let evidence = ["workbook", "mapping", "report", "tolerance", "oracle"].into_iter()
        .zip(&input.sources).zip(sources).map(|((role, retained), verified)| object([
            ("role", text(role)), ("source_key", text(&verified.source_key)),
            ("sha256", text(retained.raw.source_sha256.to_hex())), ("blake3", text(retained.raw.content_digest)),
            ("cas_root", text(retained.raw.cas_root)), ("retrieved_unix_seconds", number(verified.metadata.retrieved_at.unix_seconds())),
            ("references", JsonValue::Array(verified.refs.iter().map(|reference| object([
                ("context", text(reference.context.as_str())), ("sequence", number(reference.seq)), ("digest", text(reference.digest)),
            ])).collect())),
        ])).collect();
    data.insert("source_evidence".into(), JsonValue::Array(evidence));
    data.insert("untrusted".into(), JsonValue::Array(untrusted));
    Some(WorkpaperResolved { conforms, data })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fpline_envelope::{Envelope, Mode};

    #[test]
    fn source_text_satisfies_the_real_envelope_untrusted_contract() {
        let source_ref = format!("{}:lower_percentile_formula:{}!XFD1048576", "1".repeat(64), "S".repeat(255));
        let quoted = quoted_text(source_ref, &format!("label.{}", "2".repeat(64)), "=PERCENTILE.INC(Data!F2:F197,0.1)");
        let JsonValue::Object(fields) = &quoted else { panic!("source quote must be an object") };
        assert_eq!(fields.keys().map(String::as_str).collect::<Vec<_>>(), ["lane", "sha256", "source_ref", "text"]);
        let data = BTreeMap::from([("untrusted".into(), JsonValue::Array(vec![quoted]))]);
        Envelope::result("ratebase.known_answer", None, Mode::Shadow, data)
            .expect("source quote must pass the production envelope validator");
    }
}
