//! Exact, source-backed annual multiplier diagnostics after aggregate guards.
use std::collections::BTreeMap;

use fpline_core::Digest;
use fpline_envelope::JsonValue;
use fpline_regscreen::multiplier::{AnnualPrecision, AnnualReconstruction,
    MonthlySet, ObservationStatus, PinnedRounding, SourcePin};
use fpline_time::AvailabilityTime;
use fpline_units::{Rational, RoundingMode};

use crate::fuel_inputs::codec::atoms::{availability, cut, interval, number, object, text};
use crate::notice_inputs::{NoticeInput, ResolvedNotice};

fn quoted_text(source_ref: String, sha256: String, lane: &str, value: &str) -> JsonValue {
    object([
        ("source_ref", text(source_ref)), ("sha256", text(sha256)),
        ("lane", text(lane)), ("text", text(value)),
    ])
}

fn rational(value: Rational) -> JsonValue {
    text(format!("{}/{}", value.numerator(), value.denominator()))
}
fn six(value: i128) -> JsonValue {
    let unsigned = value.unsigned_abs();
    text(format!("{}{}.{:06}", if value < 0 { "-" } else { "" }, unsigned / 1_000_000, unsigned % 1_000_000))
}
fn mode(value: RoundingMode) -> &'static str {
    match value {
        RoundingMode::Exact => "exact", RoundingMode::TowardZero => "toward_zero",
        RoundingMode::AwayFromZero => "away_from_zero", RoundingMode::Floor => "floor",
        RoundingMode::Ceiling => "ceiling", RoundingMode::HalfUp => "half_up",
        RoundingMode::HalfDown => "half_down", RoundingMode::HalfEven => "half_even",
        RoundingMode::HalfAwayFromZero => "half_away_from_zero", RoundingMode::HalfTowardZero => "half_toward_zero",
    }
}
fn pin(value: &SourcePin) -> JsonValue {
    let spec = value.spec();
    object([
        ("fingerprint", text(value.fingerprint())), ("sha256", text(Digest::from_bytes(spec.source_sha256))),
        ("receipt", text(spec.receipt.as_str())), ("receipt_digest", text(spec.receipt_digest)),
        ("sequence", number(spec.sequence)), ("locator", text(&spec.locator)), ("vintage", text(&spec.vintage)),
        ("publication", availability(AvailabilityTime::Supported(spec.publication_time))),
        ("available_to_decider", availability(spec.available_to_decider)),
    ])
}
fn rounding(value: &PinnedRounding) -> JsonValue {
    object([("id", text(&value.id)), ("mode", text(mode(value.mode))), ("source", pin(&value.source))])
}
fn annual(value: &AnnualReconstruction) -> JsonValue {
    object([
        ("year", number(value.year())), ("raw_monthly_mean_exact", rational(value.raw_monthly_mean())),
        ("applied_annual_value_exact", rational(value.applied_annual_value())),
        ("mean_minus_published_exact", value.mean_minus_published().map_or(JsonValue::Null, rational)),
        ("rounded_integer", value.rounding().map_or(JsonValue::Null, |value| number(value.value))),
    ])
}
fn monthly(value: &MonthlySet) -> JsonValue {
    let spec = value.spec();
    object([
        ("fingerprint", text(value.fingerprint())), ("series_id", text(&spec.series_id)),
        ("calendar_year", number(spec.calendar_year)), ("release_vintage", text(&spec.release_vintage)),
        ("source", pin(&spec.source)), ("observed_months", number(spec.observations.len())),
        ("observations", JsonValue::Array(spec.observations.iter().map(|row| object([
            ("year", number(row.period.year())), ("month", number(row.period.month())),
            ("raw_token", text(&row.raw_token)), ("release_vintage", text(&row.release_vintage)),
            ("status", text(match row.status { ObservationStatus::Preliminary => "preliminary",
                ObservationStatus::Final => "final", ObservationStatus::Unmarked => "unmarked" })),
            ("source", pin(&row.source)),
        ])).collect())),
    ])
}
fn precision(value: &AnnualPrecision) -> JsonValue {
    match value {
        AnnualPrecision::PublishedFigures { decimal_places, prior, recent } => object([
            ("kind", text("published_figures")), ("decimal_places", number(decimal_places)),
            ("prior", object([("year", number(prior.year)), ("raw_token", text(&prior.raw_token)), ("source", pin(&prior.source))])),
            ("recent", object([("year", number(recent.year)), ("raw_token", text(&recent.raw_token)), ("source", pin(&recent.source))])),
        ]),
        AnnualPrecision::RoundedMonthlyMean { decimal_places, rounding: rule } => object([
            ("kind", text("rounded_monthly_mean")), ("decimal_places", number(decimal_places)), ("rounding", rounding(rule)),
        ]),
        AnnualPrecision::Unstated => object([("kind", text("unstated"))]),
    }
}

pub(crate) fn benchmark(resolved: &ResolvedNotice) -> (bool, JsonValue) {
    if resolved.view.index_year != 2026 {
        return (true, object([("profile", text("captured_notice_basis")), ("conforms", JsonValue::Bool(true))]));
    }
    let reconstruction = &resolved.reconstruction;
    let basis = reconstruction.notice().spec();
    let series = basis.series_id == "WPUFD49207";
    let adjustment = basis.signed_adjustment == Rational::new(-11, 2000).expect("constant signed adjustment");
    let precision = matches!(&basis.annual_precision, AnnualPrecision::PublishedFigures { decimal_places: 1, .. });
    let annuals = reconstruction.prior().applied_annual_value() == Rational::new(2577, 10).expect("constant annual value")
        && reconstruction.recent().applied_annual_value() == Rational::new(2628, 10).expect("constant annual value");
    let published = reconstruction.published_millionths() == 1_014_290;
    let conforms = series && adjustment && precision && annuals && published;
    (conforms, object([
        ("profile", text("D-11-July-2026")), ("conforms", JsonValue::Bool(conforms)),
        ("unadjusted_series_matches", JsonValue::Bool(series)), ("signed_adjustment_matches", JsonValue::Bool(adjustment)),
        ("published_one_decimal_precision", JsonValue::Bool(precision)), ("published_annual_figures_match", JsonValue::Bool(annuals)),
        ("published_multiplier_matches", JsonValue::Bool(published)),
    ]))
}

pub(crate) fn case(input: &NoticeInput, resolved: &ResolvedNotice) -> Option<(bool, JsonValue)> {
    let view = &resolved.view;
    let reconstruction = &resolved.reconstruction;
    let basis = reconstruction.notice().spec();
    let (benchmark_matches, benchmark_controls) = benchmark(resolved);
    let conforms = benchmark_matches && reconstruction.matches_published();
    let lane = if resolved.restrictions.label.is_public() { "public".to_owned() }
        else { format!("label.{}", resolved.restrictions.label.digest()) };
    let mut fields = BTreeMap::from([
        ("id".into(), text(input.spec.id.as_str())), ("index_year".into(), number(view.index_year)),
        ("declaration_digest".into(), text(input.fingerprint().ok()?)),
        ("state".into(), text(if conforms { "matched" } else { "mismatch" })),
        ("conforms".into(), JsonValue::Bool(conforms)),
        ("published_comparison_conforms".into(), JsonValue::Bool(reconstruction.matches_published())),
        ("benchmark_controls".into(), benchmark_controls),
        ("computed_millionths".into(), number(reconstruction.computed_millionths())),
        ("published_millionths".into(), number(reconstruction.published_millionths())),
        ("computed_multiplier".into(), six(reconstruction.computed_millionths())),
        ("published_multiplier".into(), six(reconstruction.published_millionths())),
        ("residual_millionths".into(), number(reconstruction.residual_millionths().ok()?)),
        ("exact_unrounded".into(), rational(reconstruction.exact_unrounded())),
        ("raw_monthly_unrounded".into(), rational(reconstruction.raw_monthly_unrounded())),
        ("prior_annual".into(), annual(reconstruction.prior())), ("recent_annual".into(), annual(reconstruction.recent())),
        ("monthly_sets".into(), object([
            ("prior", monthly(reconstruction.prior_monthly_set())), ("recent", monthly(reconstruction.recent_monthly_set())),
        ])),
        ("notice_basis".into(), object([
            ("fingerprint", text(reconstruction.notice().fingerprint())),
            ("series_id", text(&basis.series_id)), ("monthly_calendar", text("calendar_year")),
            ("signed_adjustment_exact", rational(basis.signed_adjustment)),
            ("derived_offset_exact", rational(reconstruction.notice().derived_offset().ok()?)),
            ("adjustment_source", pin(&basis.adjustment_source)),
            ("annual_precision", precision(&basis.annual_precision)), ("multiplier_rounding", rounding(&basis.multiplier_rounding)),
            ("published_multiplier_source", pin(&basis.published_multiplier_source)),
            ("prior_monthly_set_digest", text(basis.prior_monthly_set)), ("recent_monthly_set_digest", text(basis.recent_monthly_set)),
        ])),
        ("accession".into(), text(&view.accession)), ("version".into(), text(&view.version)),
        ("selected_fact".into(), text(&view.selected_fact)),
        ("notice_source_sha256".into(), text(input.spec.versions.get(&view.selected_fact)?.notice_source.to_hex())),
        ("status_witness".into(), text(view.status_witness)),
        ("selection_fingerprint".into(), text(view.selection_fingerprint)),
        ("reconstruction_fingerprint".into(), text(view.reconstruction_fingerprint)),
        ("assessment_fingerprint".into(), text(view.fingerprint)),
        ("effective_interval".into(), interval(view.interval)), ("source_effective_interval".into(), interval(view.source_effective)),
        ("publication_time".into(), availability(AvailabilityTime::Supported(view.publication_time))),
        ("served_filing_cut".into(), cut(&resolved.cut)), ("served_legal_cut".into(), cut(&resolved.legal_cut)),
        ("served_source_cut".into(), cut(&resolved.source_cut)),
        // The existing adapter checks the owner's original time/sequence and
        // causal mapping evidence. Only served cuts above are retained anchors.
        ("owner_declared_interpretation_cut".into(), cut(&input.spec.cut)),
        ("source_reference".into(), text(&view.source_reference)),
        ("mapping_evidence".into(), object([
            ("sha256", text(resolved.mapping_capture.raw.source_sha256.to_hex())),
            ("blake3", text(resolved.mapping_capture.raw.content_digest)), ("cas_root", text(resolved.mapping_capture.raw.cas_root)),
        ])),
        ("source_evidence".into(), JsonValue::Array(resolved.sources.iter().map(|source| object([
            ("source_key", text(&source.source_key)), ("sha256", text(source.spec.source.to_hex())),
            ("blake3", text(source.capture.raw.content_digest)), ("cas_root", text(source.capture.raw.cas_root)),
            ("vintage", text(&source.spec.vintage)), ("publication", availability(source.spec.publication)),
            ("available_to_decider", availability(source.spec.available_to_decider)),
        ])).collect())),
        ("evidence_refs".into(), JsonValue::Array(resolved.evidence_refs.iter().map(|reference| object([
            ("context", text(reference.context.as_str())), ("sequence", number(reference.seq)), ("digest", text(reference.digest)),
        ])).collect())),
        ("untrusted".into(), JsonValue::Array(resolved.terms.iter().map(|term| quoted_text(
            format!("{}:{}:{}..{}", term.span.source.to_hex(), term.role, term.span.start, term.span.end),
            term.text_sha256.to_hex(), &lane, &term.text,
        )).collect())),
    ]);
    if view.index_year == 2026 {
        fields.insert("b5_historical_comparator".into(), object([
            ("role", text("failed_historical_comparator")), ("millionths", number(1_014_222)),
            ("multiplier", six(1_014_222)), ("matches_published", JsonValue::Bool(reconstruction.published_millionths() == 1_014_222)),
            ("difference_from_published_millionths", 1_014_222_i128.checked_sub(reconstruction.published_millionths()).map_or(JsonValue::Null, number)),
        ]));
    }
    Some((conforms, JsonValue::Object(fields)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use fpline_envelope::{Envelope, Mode};

    #[test]
    fn source_text_satisfies_the_real_envelope_untrusted_contract() {
        let value = "The annual multiplier is 1.014290.";
        let sha = Digest::from_bytes(fpline_core::hash::sha256_bytes(value.as_bytes())).to_hex();
        let quoted = quoted_text(format!("{}:published_clause:20..53", "1".repeat(64)),
            sha, &format!("label.{}", "2".repeat(64)), value);
        let JsonValue::Object(fields) = &quoted else { panic!("source quote must be an object") };
        assert_eq!(fields.keys().map(String::as_str).collect::<Vec<_>>(), ["lane", "sha256", "source_ref", "text"]);
        let data = BTreeMap::from([("untrusted".into(), JsonValue::Array(vec![quoted]))]);
        Envelope::result("ratebase.known_answer", None, Mode::Shadow, data)
            .expect("source quote must pass the production envelope validator");
    }

    #[test]
    fn six_decimal_rendering_preserves_negative_and_subunit_values() {
        assert_eq!(six(1_014_290).as_str(), Some("1.014290"));
        assert_eq!(six(-68).as_str(), Some("-0.000068"));
        assert_eq!(six(0).as_str(), Some("0.000000"));
        assert_eq!(six(i128::MIN).as_str(), Some("-170141183460469231731687303715884.105728"));
    }
}
