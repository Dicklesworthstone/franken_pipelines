//! Source-bearing CER comparison output, after the complete disclosure guard.
//!
//! These are projections of the shared coverage and comparison owners. No
//! ratios, qualified slots or replacement daily observations are computed here.
use std::collections::{BTreeMap, BTreeSet};

use fpline_claim::{
    FilingAdmission, FilingPeriod, FilingRespondent,
    boundary_coverage::{BoundaryHeatBasis, BoundaryMeterIndependence, BoundarySeriesKind,
        BoundaryState, BoundaryWindowKey, BoundaryWindowView},
    filing_quarters::{FilingQuarterConstruction, FilingQuarterInputs, FilingQuarterRequest, FilingQuarterSource},
};
use fpline_core::Digest;
use fpline_envelope::JsonValue;
use fpline_ledger::ContextRef;
use fpline_regscreen::cross_schedule_fuel::{
    CerComparison, CerExplanation, CerExplanationCause, CerWindowClass, CerWindowView,
};
use fpline_time::{AvailabilityTime, CivilDate, TimeInterval};
use fpline_units::{BasisDefinition, BasisRow, BtuDef, Rational};

use crate::fuel_cer::{FuelCerCaptureEvidence, FuelCerProvenance};

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.into(), value)).collect())
}
fn text(value: impl ToString) -> JsonValue { JsonValue::string(value.to_string()) }
fn number(value: impl ToString) -> JsonValue { JsonValue::Number(value.to_string()) }
fn ratio(value: Rational) -> JsonValue { text(format!("{}/{}", value.numerator(), value.denominator())) }
fn optional_ratio(value: Option<Rational>) -> JsonValue { value.map_or(JsonValue::Null, ratio) }
fn interval(value: TimeInterval) -> JsonValue { object([
    ("start_unix_seconds", number(value.start().unix_seconds())),
    ("end_unix_seconds", number(value.end().unix_seconds())), ("end_exclusive", JsonValue::Bool(true)),
]) }
fn availability(value: AvailabilityTime) -> JsonValue {
    match value {
        AvailabilityTime::Unknown => object([("state", text("unknown"))]),
        AvailabilityTime::Supported(value) => object([("state", text("supported")),
            ("earliest_unix_seconds", number(value.earliest().unix_seconds())),
            ("latest_unix_seconds", number(value.latest().unix_seconds()))]),
    }
}
fn reference(value: ContextRef) -> JsonValue { object([
    ("context", text(value.context.as_str())), ("seq", number(value.seq)), ("digest", text(value.digest)),
]) }
fn dates(values: &[CivilDate]) -> JsonValue { object([
    ("count", number(values.len())), ("dates", JsonValue::Array(values.iter().map(text).collect())),
]) }
fn window_key(value: BoundaryWindowKey) -> JsonValue {
    let (kind, year, quarter) = match value {
        BoundaryWindowKey::Annual(year) => ("annual", year, JsonValue::Null),
        BoundaryWindowKey::Quarter { year, quarter } => ("quarter", year, number(quarter)),
    };
    object([("kind", text(kind)), ("year", number(year)), ("quarter", quarter)])
}
fn boundary_state(value: BoundaryState) -> &'static str {
    match value { BoundaryState::Failed => "failed", BoundaryState::Provisional => "provisional", BoundaryState::Qualified => "qualified" }
}
fn construction(value: FilingQuarterConstruction) -> &'static str {
    match value {
        FilingQuarterConstruction::Direct => "direct",
        FilingQuarterConstruction::CompatibleYtdDifference => "compatible_ytd_difference",
        FilingQuarterConstruction::AnnualMinusYtd => "annual_minus_ytd",
    }
}
fn owner_admission(value: &FilingAdmission, witnesses: &mut BTreeSet<Digest>) -> Option<JsonValue> {
    let fingerprint = value.fingerprint().ok()?;
    witnesses.insert(value.witness);
    Some(object([
        ("authority", text("owner-declared")), ("declared_cell_fil_seq", number(value.sequence)),
        ("declared_ordinal", number(value.ordinal)), ("available_to_decider", availability(value.available_to_decider)),
        ("witness", text(value.witness)), ("fingerprint", text(fingerprint)),
    ]))
}
fn basis(value: &BasisRow) -> Option<JsonValue> {
    let BasisDefinition::Energy { btu, joules_per_btu } = value.definition() else { return None; };
    Some(object([
        ("id", text(value.id().as_str())), ("unit", text(value.unit().symbol())),
        ("btu_definition", text(match btu { BtuDef::It => "it", BtuDef::F59 => "f59", BtuDef::F60 => "f60", BtuDef::Thermochemical => "thermochemical" })),
        ("joules_per_btu_exact", ratio(*joules_per_btu)),
        ("source", object([("reference", text(value.source().reference())), ("digest", text(value.source().digest()))])),
    ]))
}
fn heat_basis(value: &BoundaryHeatBasis) -> JsonValue {
    match value {
        BoundaryHeatBasis::Fixed { gigajoules_per_thousand_cubic_metres, source } => object([
            ("kind", text("fixed")), ("gigajoules_per_thousand_cubic_metres_exact", ratio(*gigajoules_per_thousand_cubic_metres)),
            ("source_sha256", text(source.to_hex())),
        ]),
        BoundaryHeatBasis::Daily { source } => object([("kind", text("daily")), ("source_sha256", text(source.to_hex()))]),
    }
}
fn boundary_window(key: BoundaryWindowKey, value: &BoundaryWindowView) -> JsonValue {
    let refusal = value.refusal().map_or(JsonValue::Null, |error| object([
        ("reason", text(error)), ("refusal_code", number(error.refusal_code().unwrap_or(201))),
    ]));
    object([
        ("window", window_key(key)), ("period", interval(value.expected_period())),
        ("coverage_rule_state", text(boundary_state(value.state()))),
        ("numerator_dth_exact", optional_ratio(value.numerator_dth())),
        ("receipts_dth_exact", optional_ratio(value.receipts_dth())),
        ("ratio_exact", optional_ratio(value.share())), ("lower_ratio_exact", optional_ratio(value.lower_share())),
        ("break_even_gigajoules_per_thousand_cubic_metres_exact", optional_ratio(value.break_even_gigajoules_per_thousand_cubic_metres())),
        ("missing_days", dates(value.missing_days())), ("duplicate_days", dates(value.duplicate_days())),
        ("unavailable_days", dates(value.unavailable_days())), ("refusal", refusal),
        ("quarter_construction", value.quarter().map_or(JsonValue::Null, |quarter| object([
            ("kind", text(construction(quarter.construction()))), ("value_dth_exact", ratio(quarter.value())),
            ("independent_of_annual", JsonValue::Bool(quarter.independent_of_annual())),
        ]))),
    ])
}
fn cause(value: CerExplanationCause) -> &'static str {
    match value {
        CerExplanationCause::CalendarConvention => "calendar_convention",
        CerExplanationCause::EntityConvention => "entity_convention",
        CerExplanationCause::Monchy2020Exception => "monchy_2020_exception",
    }
}
fn explanation(value: &CerExplanation, owner_witnesses: &mut BTreeSet<Digest>) -> Option<JsonValue> {
    Some(object([
        ("cause", text(cause(value.cause))), ("boundary_fingerprint", text(value.boundary_fingerprint)),
        ("source_sha256", text(value.source.to_hex())), ("locator", text(&value.locator)),
        ("owner_admission", owner_admission(&value.admission, owner_witnesses)?),
        ("affected_days", JsonValue::Array(value.affected_days.iter().map(|(date, citation)| object([
            ("date", text(date)), ("source_sha256", text(citation.source.to_hex())), ("locator", text(&citation.locator)),
        ])).collect())),
    ]))
}
fn comparison_window(key: BoundaryWindowKey, value: &CerWindowView, owner_witnesses: &mut BTreeSet<Digest>) -> Option<JsonValue> {
    let (state, reason, refusal) = match &value.class {
        CerWindowClass::Coverage => ("coverage", Some("boundary_point_may_cover_part_of_system".to_owned()), None),
        CerWindowClass::WithinHeatBound => ("within_heat_bound", None, None),
        CerWindowClass::Explained(cited) => ("explained", Some(cause(*cited).to_owned()), None),
        CerWindowClass::ExplainedUnboundedFixedHeat => ("explained_unbounded_fixed_heat", Some("no_independent_adverse_heat_bound".to_owned()), None),
        CerWindowClass::UndecidableHeatBasis => ("undecidable", Some("heat_basis_uncertainty_unbounded".to_owned()), None),
        CerWindowClass::IssuerDiscrepancy => ("issuer_discrepancy", None, None),
        CerWindowClass::Refused(error) => ("refused", Some(error.to_string()), Some(error.refusal_code().unwrap_or(201))),
    };
    Some(object([
        ("window", window_key(key)), ("state", text(state)), ("reason", reason.map_or(JsonValue::Null, text)),
        ("refusal_code", refusal.map_or(JsonValue::Null, number)),
        ("delta_dth_exact", optional_ratio(value.delta_dth)), ("relative_delta_exact", optional_ratio(value.relative_delta)),
        ("discrepancy_threshold_ratio_exact", optional_ratio(value.discrepancy_threshold)),
        ("boundary", boundary_window(key, &value.boundary)),
        ("explanation", match &value.explanation { Some(value) => explanation(value, owner_witnesses)?, None => JsonValue::Null }),
    ]))
}
fn slot(value: &FilingQuarterSource, evidence: &mut BTreeSet<Digest>) -> JsonValue {
    let binding = &value.binding;
    let selected = value.selected.as_ref().map_or(JsonValue::Null, |selected| {
        evidence.insert(selected.selection_digest()); evidence.insert(selected.admission_witness());
        evidence.extend(selected.revision_witnesses().iter().copied()); evidence.extend(selected.order_witness());
        object([
            ("fact_id", text(selected.fact().id().as_str())), ("filing_id", text(selected.fact().filing_id().as_str())),
            ("source_sha256", text(selected.fact().source_sha256().to_hex())),
            ("issuer_vintage", crate::filing_wire::vintage(selected.fact().key().vintage)),
            ("selection_digest", text(selected.selection_digest())), ("admission_witness", text(selected.admission_witness())),
            ("revision_witnesses", JsonValue::Array(selected.revision_witnesses().iter().map(text).collect())),
            ("order_witness", selected.order_witness().map_or(JsonValue::Null, text)),
            ("material_sources", JsonValue::Array(selected.material_source_sha256s().iter().map(|source| text(source.to_hex())).collect())),
            ("input_anchor", text(selected.cut().anchor().as_str())), ("cell_fil_seq", number(selected.cut().sequence())),
            ("decision_unix_seconds", number(selected.cut().at().unix_seconds())),
        ])
    });
    let respondent = match &binding.cell.respondent {
        FilingRespondent::Cid(id) => object([("kind", text("cid")), ("value", text(id.as_str()))]),
        FilingRespondent::Opid(id) => object([("kind", text("opid")), ("value", number(id))]),
    };
    let period = match binding.cell.period {
        FilingPeriod::Instant(at) => object([("kind", text("instant")), ("unix_seconds", number(at.unix_seconds()))]),
        FilingPeriod::Duration(value) => object([("kind", text("duration")), ("interval", interval(value))]),
    };
    object([
        ("respondent", respondent), ("form", crate::filing_wire::form(&binding.cell.form)),
        ("period", period), ("locator", crate::filing_wire::locator(&binding.cell.locator)),
        ("parser", text(binding.extraction.parser.as_str())), ("parser_version", text(binding.extraction.parser_version.as_str())),
        ("source_sha256s", JsonValue::Array(binding.source_sha256s.iter().map(|source| text(source.to_hex())).collect())),
        ("expected_fact", binding.expected_fact.as_ref().map_or(JsonValue::Null, |id| text(id.as_str()))),
        ("selection", selected),
    ])
}
fn quarter(year: i32, value: &FilingQuarterRequest, evidence: &mut BTreeSet<Digest>, owner_witnesses: &mut BTreeSet<Digest>) -> Option<JsonValue> {
    let inputs = match &value.inputs {
        FilingQuarterInputs::Direct(source) => object([("kind", text("direct")), ("source", slot(source, evidence))]),
        FilingQuarterInputs::YtdDifference { current, previous } => object([
            ("kind", text("ytd_difference")), ("current", slot(current, evidence)), ("previous", slot(previous, evidence)),
        ]),
        FilingQuarterInputs::AnnualMinusYtd { annual, through_q3 } => object([
            ("kind", text("annual_minus_ytd")), ("annual", slot(annual, evidence)), ("through_q3", slot(through_q3, evidence)),
        ]),
    };
    Some(object([
        ("year", number(year)), ("quarter", number(value.quarter)), ("inputs", inputs),
        ("mapping_source_sha256", text(value.contract.mapping_source.to_hex())),
        ("issuer_vintage", crate::filing_wire::vintage(value.contract.vintage)),
        ("reporting_utc_offset_seconds", number(value.contract.reporting_utc_offset_seconds)),
        ("input_anchor", text(value.contract.cut.anchor().as_str())), ("cell_fil_seq", number(value.contract.cut.sequence())),
        ("decision_unix_seconds", number(value.contract.cut.at().unix_seconds())),
        ("owner_admission", owner_admission(&value.contract.admission, owner_witnesses)?),
    ]))
}
fn capture(value: &FuelCerCaptureEvidence, evidence: &mut BTreeSet<Digest>) -> JsonValue {
    evidence.extend([value.content_digest, value.cas_root, value.committed.digest]);
    evidence.extend(value.refs.iter().map(|reference| reference.digest));
    object([
        ("source_key", text(&value.source_key)), ("source_sha256", text(value.source_sha256.to_hex())),
        ("cas_blake3", text(value.cas_root)), ("content_blake3", text(value.content_digest)),
        ("committed", reference(value.committed)),
        ("evidence_refs", JsonValue::Array(value.refs.iter().copied().map(reference).collect())),
        ("retrieved_unix_seconds", number(value.retrieved_at.unix_seconds())),
        ("issuer_interpretation_authority", text("owner-declared-from-captured-evidence")),
        ("revision", number(value.revision)), ("revision_source_sha256", text(value.revision_source.to_hex())),
        ("publication", availability(value.publication)), ("publication_source_sha256", text(value.publication_source.to_hex())),
    ])
}
fn provenance(value: &FuelCerProvenance, panel: Option<(i32, i32)>, evidence: &mut BTreeSet<Digest>, owner_witnesses: &mut BTreeSet<Digest>) -> Option<JsonValue> {
    let series = &value.series;
    let key = series.key(); let selected = series.capture();
    evidence.extend([series.fingerprint(), series.schema().fingerprint()]);
    owner_witnesses.extend(series.material_witnesses().iter().copied());
    let panel_rows = panel.map_or(JsonValue::Null, |(first, last)| JsonValue::Array(series.rows().iter()
        .filter(|row| (first..=last).contains(&row.date.year())).map(|row| object([
            ("date", text(row.date)), ("record", number(row.record)), ("locator", text(&row.locator)),
        ])).collect()));
    let mut payload = object([
        ("series_key", object([
            ("company", text(&key.company)), ("pipeline", text(&key.pipeline)), ("point", text(&key.point)),
            ("direction", text(&key.direction)), ("trade_type", text(&key.trade_type)),
            ("commodity", key.commodity.as_deref().map_or(JsonValue::Null, text)),
            ("product", key.product.as_deref().map_or(JsonValue::Null, text)),
        ])),
        ("selection_digest", text(series.fingerprint())),
        ("schema", object([("id", text(series.schema().id().as_str())), ("fingerprint", text(series.schema().fingerprint())),
            ("source_sha256", text(series.schema().source().to_hex())),
            ("headers", JsonValue::Array(series.schema().headers().iter().map(text).collect()))])),
        ("selected_capture", object([
            ("source_key", text(&selected.source_key)), ("source_sha256", text(selected.source_sha256.to_hex())),
            ("revision", number(selected.revision)), ("revision_source_sha256", text(selected.revision_source.to_hex())),
            ("publication", availability(selected.publication)), ("publication_source_sha256", text(selected.publication_source.to_hex())),
            ("retrieved_unix_seconds", number(selected.retrieved_at.unix_seconds())),
            ("owner_admission", owner_admission(&selected.admission, owner_witnesses)?),
        ])),
        ("input_anchor", text(series.cut().anchor().as_str())), ("cell_fil_seq", number(series.cut().sequence())),
        ("decision_unix_seconds", number(series.cut().at().unix_seconds())),
        ("material_sources", JsonValue::Array(series.material_sources().iter().map(|source| text(source.to_hex())).collect())),
        ("owner_material_witnesses", JsonValue::Array(series.material_witnesses().iter().map(text).collect())),
        ("owner_material_sequence", number(series.material_sequence())),
        ("owner_material_availability", availability(series.material_availability())),
        ("selected_row_count", number(series.rows().len())),
        ("withdrawn_dates", JsonValue::Array(series.withdrawn_dates().iter().map(text).collect())),
        ("panel_row_locators", panel_rows),
        ("captures", JsonValue::Array(value.captures.iter().map(|value| capture(value, evidence)).collect())),
    ]);
    if let Some(slice) = &value.decision_slice {
        use fpline_harvest::cer::CerSliceUse;
        let CerSliceUse::Decision { catalog, expected_seconds, tolerance_seconds, published } = slice.usage() else {
            return None;
        };
        let JsonValue::Object(row) = &mut payload else { return None; };
        evidence.extend([slice.fingerprint(), slice.coverage().fingerprint(), catalog.digest]);
        let origin = slice.coverage().last_complete()?;
        row.insert("decision_slice".into(), object([
            ("slice_digest", text(slice.fingerprint())),
            ("coverage_digest", text(slice.coverage().fingerprint())),
            ("catalog_epoch", number(catalog.epoch)), ("catalog_digest", text(catalog.digest)),
            ("complete_energy_days", number(slice.coverage().complete_count())),
            ("expected_seconds", number(expected_seconds)), ("tolerance_seconds", number(tolerance_seconds)),
            ("last_material_revision", number(origin.revision)),
            ("last_material_source_sha256", text(origin.source_sha256.to_hex())),
            ("last_material_publication", availability(AvailabilityTime::Supported(published))),
        ]));
    }
    Some(payload)
}

/// Project one authorized D-14 panel from the same evidence used by the
/// cross-schedule screen. Only the three annual and twelve quarterly windows
/// belong to this read, not the separate five fuel comparisons.
pub(crate) fn coverage_data(
    input: &crate::fuel_inputs::CrossScheduleInput,
    key: &fpline_regscreen::cross_schedule_fuel::FuelCaseKey,
    resolved: &crate::fuel_inputs::ResolvedCrossSchedule,
    context: &fpline_claim::ViewContext<'_>,
) -> Option<(BTreeMap<String, JsonValue>, String)> {
    let snapshot = &resolved.view.snapshot;
    let result = &resolved.view.cases.get(key)?.cer_comparison;
    let CerComparison::Compared(view) = result else { return None };
    let coverage = &view.coverage;
    let request = coverage.request();
    if request.system != key.system || request.cid != key.cid || request.cut != snapshot.cut {
        return None;
    }
    let mut evidence = BTreeSet::new();
    let mut witnesses = BTreeSet::new();
    let JsonValue::Object(mut panel) = comparison(
        result, resolved.cer_provenance.get(key), &mut evidence, &mut witnesses,
    )? else { return None };
    let data = BTreeMap::from([
        ("input_anchor".into(), text(snapshot.cut.anchor().as_str())),
        ("input_anchor_digest".into(), text(resolved.input_anchor_digest.to_hex())),
        ("decision_unix_seconds".into(), number(snapshot.cut.at().unix_seconds())),
        ("vintage".into(), text("latest-at-cut")),
        ("declaration_id".into(), text(snapshot.id.as_str())),
        ("declaration_digest".into(), text(input.fingerprint().ok()?.to_hex())),
        ("case_year".into(), number(key.year)),
        ("disclosure_policy_epoch".into(), number(context.policy.epoch())),
        ("disclosure_policy_digest".into(), text(context.policy.digest().to_hex())),
        ("engine".into(), panel.remove("engine")?),
        ("coverage".into(), panel.remove("coverage")?),
        ("source_slots".into(), panel.remove("source_slots")?),
        ("provenance".into(), panel.remove("provenance")?),
        ("qualified".into(), JsonValue::Bool(coverage.require_qualified().is_ok())),
        ("assured".into(), JsonValue::Bool(false)),
        ("system_slot_promoted".into(), JsonValue::Bool(false)),
    ]);
    let heat = match &request.series.heat_basis {
        BoundaryHeatBasis::Fixed { gigajoules_per_thousand_cubic_metres: h, .. } =>
            format!("fixed {}/{} GJ per thousand cubic metres", h.numerator(), h.denominator()),
        BoundaryHeatBasis::Daily { .. } => "daily".to_owned(),
    };
    let reason = match coverage.state() {
        BoundaryState::Failed => "A required window is invalid or below 80%.",
        BoundaryState::Provisional if request.adverse_heat.is_none() => "No independent adverse heat bound.",
        BoundaryState::Provisional => "The lower bound does not clear the required margin.",
        BoundaryState::Qualified => "The panel clears the point and heat margin rules.",
    };
    let mut summary = format!("{} {} D-14 {} over {}–{}. Heat basis {heat}. {reason}",
        key.system.as_str().escape_default(), key.cid.as_str(), boundary_state(coverage.state()),
        request.last_complete_year - 2, request.last_complete_year);
    if let Some(margin) = coverage.heat_margin() {
        let min = margin.minimum_quarter_share;
        summary.push_str(&format!(" Minimum quarterly share {}/{}.", min.numerator(), min.denominator()));
    }
    summary.push_str(" No slot designation. ");
    summary.push_str(&coverage.id());
    Some((data, summary))
}

pub(crate) fn comparison(
    view: &CerComparison, source: Option<&FuelCerProvenance>,
    evidence: &mut BTreeSet<Digest>, owner_witnesses: &mut BTreeSet<Digest>,
) -> Option<JsonValue> {
    let view = match view {
        CerComparison::NoMatchedSeries => return Some(object([("state", text("unsupported")), ("reason", text("no_matched_series"))])),
        CerComparison::Refused(error) => return Some(object([
            ("state", text("refused")), ("reason", text(error)), ("refusal_code", number(error.refusal_code().unwrap_or(201))),
            ("assured", JsonValue::Bool(false)), ("system_slot_promoted", JsonValue::Bool(false)),
            ("provenance", match source { Some(source) => provenance(source, None, evidence, owner_witnesses)?, None => JsonValue::Null }),
        ])),
        CerComparison::Compared(view) => view,
    };
    let source = source?;
    let coverage = &view.coverage; let request = coverage.request();
    if coverage.windows().len() != 15 || view.windows.len() != 5
        || request.series.selection_digest != source.series.fingerprint() { return None; }
    evidence.insert(coverage.fingerprint());
    owner_witnesses.extend(request.series.material_witnesses.iter().copied());
    let conversion = coverage.conversion();
    let adverse_heat = match &request.adverse_heat {
        None => JsonValue::Null,
        Some(value) => object([
            ("source_sha256", text(value.source.to_hex())), ("locator", text(&value.locator)),
            ("series_selection_digest", text(value.series_selection_digest)), ("period", interval(value.period)),
            ("reporting_utc_offset_seconds", number(value.reporting_utc_offset_seconds)),
            ("adverse_fraction_exact", ratio(value.adverse_fraction)), ("heat_basis", heat_basis(&value.heat_basis)),
            ("owner_admission", owner_admission(&value.admission, owner_witnesses)?),
        ]),
    };
    let quarters = request.quarterly_receipts.iter().map(|((year, _), value)|
        quarter(*year, value, evidence, owner_witnesses)).collect::<Option<Vec<_>>>()?;
    let comparison_windows = view.windows.iter().map(|(key, value)|
        comparison_window(*key, value, owner_witnesses)).collect::<Option<Vec<_>>>()?;
    Some(object([
        ("state", text("compared")), ("engine", text("fpline-claim::boundary_coverage")),
        ("assured", JsonValue::Bool(false)), ("system_slot_promoted", JsonValue::Bool(false)),
        ("coverage", object([
            ("id", text(coverage.id())), ("version", number(coverage.version())), ("fingerprint", text(coverage.fingerprint())),
            ("coverage_rule_state", text(boundary_state(coverage.state()))),
            ("required_annual_windows", number(3)), ("required_quarter_windows", number(12)),
            ("last_complete_year", number(request.last_complete_year)),
            ("company_id", text(request.cid.as_str())), ("system", text(request.system.as_str())),
            ("commodity", text(request.commodity.as_str())), ("reporting_utc_offset_seconds", number(request.reporting_utc_offset_seconds)),
            ("series_kind", text(match request.series.kind { BoundarySeriesKind::ReportedGasEnergy => "reported_gas_energy", BoundarySeriesKind::ScheduledGasEnergy => "scheduled_gas_energy" })),
            ("meter_independence", text(match request.meter_independence { BoundaryMeterIndependence::SameMeter => "same_meter", BoundaryMeterIndependence::Independent => "independent", BoundaryMeterIndependence::Unknown => "unknown" })),
            ("mapping_source_sha256", text(request.mapping_source.to_hex())),
            ("owner_admission", owner_admission(&request.admission, owner_witnesses)?),
            ("conversion", object([("registry_id", text(conversion.registry_id)),
                ("gigajoules_per_dth_exact", ratio(conversion.gigajoules_per_dth)), ("basis", basis(&conversion.basis)?)])),
            ("heat_basis", heat_basis(&request.series.heat_basis)), ("adverse_heat_bound", adverse_heat),
            ("heat_margin", coverage.heat_margin().map_or(JsonValue::Null, |value| object([
                ("minimum_quarter_ratio_exact", ratio(value.minimum_quarter_share)),
                ("break_even_gigajoules_per_thousand_cubic_metres_exact", optional_ratio(value.break_even_gigajoules_per_thousand_cubic_metres)),
                ("maximum_adverse_fraction_exact", ratio(value.maximum_adverse_fraction)),
            ]))),
            ("windows", JsonValue::Array(coverage.windows().iter().map(|(key, value)| boundary_window(*key, value)).collect())),
        ])),
        ("windows", JsonValue::Array(comparison_windows)),
        ("source_slots", object([
            ("annual_receipts", JsonValue::Array(request.annual_receipts.iter().map(|(year, source)|
                object([("year", number(year)), ("source", slot(source, evidence))])).collect())),
            ("quarterly_receipts", JsonValue::Array(quarters)),
        ])),
        ("provenance", provenance(source, Some((request.last_complete_year - 2, request.last_complete_year)), evidence, owner_witnesses)?),
    ]))
}
