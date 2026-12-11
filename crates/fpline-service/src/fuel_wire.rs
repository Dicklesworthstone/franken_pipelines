//! Exact, source-bearing output of the shared cross-schedule engine.
use std::collections::{BTreeMap, BTreeSet};
use fpline_claim::{FilingPeriod, ViewContext, filing_quarters::{FilingQuarterConstruction, FilingQuarterSource}};
use fpline_core::{Digest, hash::hash};
use fpline_envelope::{JsonValue, json};
use fpline_ledger::ContextRef;
use fpline_regscreen::cross_schedule_fuel::{
    AnnualQuarterView, CerComparison, CerWindowClass, CrossScheduleError, FuelObservation, FuelScreenClass,
    FuelComparison, FuelComparisonKey, FuelExplanation, FuelUnsupported, Page520Line, PeakDayView, StationFuelView, StationRowRole,
};
use fpline_units::Rational;
use crate::fuel_inputs::{CrossScheduleInput, ResolvedCrossSchedule};

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.into(), value)).collect())
}
fn text(value: impl ToString) -> JsonValue { JsonValue::string(value.to_string()) }
fn integer(value: i64) -> JsonValue { JsonValue::Number(value.to_string()) }
fn ratio(value: Rational) -> JsonValue { text(format!("{}/{}", value.numerator(), value.denominator())) }
fn optional_ratio(value: Option<Rational>) -> JsonValue { value.map_or(JsonValue::Null, ratio) }
fn reference(value: ContextRef) -> JsonValue { object([
    ("context", text(value.context.as_str())), ("seq", JsonValue::unsigned(value.seq)), ("digest", text(value.digest.to_hex())),
]) }

#[derive(Default)]
struct Counts { declared: u64, complete: u64, consistent: u64, explained: u64, discrepancy: u64, missing: u64, unsupported: u64, refused: u64, refusal: Option<u16> }
impl Counts {
    fn class(&mut self, class: &FuelScreenClass) {
        self.declared += 1;
        match class {
            FuelScreenClass::Consistent => { self.complete += 1; self.consistent += 1; },
            FuelScreenClass::ExplainedSubtotal | FuelScreenClass::ExplainedDocumentary(_) => { self.complete += 1; self.explained += 1; },
            FuelScreenClass::IssuerDiscrepancy => { self.complete += 1; self.discrepancy += 1; },
            FuelScreenClass::MissingInputs => { self.missing += 1; self.refusal.get_or_insert(270); },
            FuelScreenClass::Unsupported(_) => self.unsupported += 1,
        }
    }
    fn error(&mut self, error: &CrossScheduleError) {
        self.declared += 1; self.refused += 1;
        self.refusal.get_or_insert(error.refusal_code().unwrap_or(201));
    }
    fn cer(&mut self, comparison: &CerComparison) {
        match comparison {
            CerComparison::NoMatchedSeries => { self.declared += 1; self.unsupported += 1; },
            CerComparison::Refused(error) => self.error(error),
            CerComparison::Compared(view) => {
                self.declared += 1;
                // Comparison C depends on the shared, fixed fifteen-window
                // panel. A missing earlier quarter cannot disappear merely
                // because this case's five windows happen to be complete.
                let refused = view.coverage.windows().values().find_map(|window| window.refusal())
                    .or_else(|| view.windows.values().find_map(|window| match &window.class {
                        CerWindowClass::Refused(error) => Some(error), _ => None,
                    }));
                if let Some(error) = refused {
                    let code = error.refusal_code().unwrap_or(201);
                    if code == 270 { self.missing += 1; } else { self.refused += 1; }
                    self.refusal.get_or_insert(code);
                } else if view.windows.values().any(|window| matches!(window.class, CerWindowClass::IssuerDiscrepancy)) {
                    self.complete += 1; self.discrepancy += 1;
                } else if view.windows.values().any(|window| matches!(window.class,
                    CerWindowClass::ExplainedUnboundedFixedHeat | CerWindowClass::UndecidableHeatBasis)) {
                    // A posted conversion factor is not an independent bound
                    // on its error. Keep this explicitly unsupported even when
                    // another window is a valid partial-coverage observation.
                    self.unsupported += 1;
                } else if view.windows.values().any(|window| matches!(window.class, CerWindowClass::Explained(_))) {
                    self.complete += 1; self.explained += 1;
                } else {
                    self.complete += 1; self.consistent += 1;
                }
            },
        }
    }
    fn state(&self) -> &'static str {
        if self.refusal.is_some() { "refused" }
        else if self.discrepancy > 0 { "issuer_discrepancy" }
        // A supported sub-comparison cannot resolve a separately unsupported
        // comparison. Keep established discrepancies, but do not let partial
        // consistency or a subtotal explanation certify the whole packet.
        else if self.unsupported > 0 || self.complete == 0 { "undecidable" }
        else if self.explained > 0 { "explained" }
        else { "consistent" }
    }
    fn wire(&self) -> JsonValue { object([
        ("declared", JsonValue::unsigned(self.declared)), ("complete", JsonValue::unsigned(self.complete)),
        ("consistent", JsonValue::unsigned(self.consistent)), ("explained", JsonValue::unsigned(self.explained)),
        ("issuer_discrepancy", JsonValue::unsigned(self.discrepancy)), ("missing_inputs", JsonValue::unsigned(self.missing)),
        ("unsupported", JsonValue::unsigned(self.unsupported)), ("refused", JsonValue::unsigned(self.refused)),
    ]) }
}
fn class(value: &FuelScreenClass) -> JsonValue {
    let (state, reason) = match value {
        FuelScreenClass::Consistent => ("consistent", None),
        FuelScreenClass::ExplainedSubtotal => ("explained", Some("declared_subtotal")),
        FuelScreenClass::ExplainedDocumentary(cause) => ("explained", Some(cause.as_str())),
        FuelScreenClass::IssuerDiscrepancy => ("issuer_discrepancy", None),
        FuelScreenClass::MissingInputs => ("refused", Some("missing_inputs")),
        FuelScreenClass::Unsupported(reason) => ("unsupported", Some(match reason {
            FuelUnsupported::EmptyStationRoster => "empty_station_roster",
            FuelUnsupported::AmbiguousSubtotal => "ambiguous_subtotal",
            FuelUnsupported::SubtotalNotEstablished => "subtotal_not_established",
            FuelUnsupported::NegativeFuel => "negative_fuel",
            FuelUnsupported::ConstructionIdentity => "construction_identity",
            FuelUnsupported::NegativeDeliveries => "negative_deliveries",
        })),
    };
    object([("state", text(state)), ("reason", reason.map_or(JsonValue::Null, text)),
        ("refusal_code", value.refusal_code().map_or(JsonValue::Null, |code| JsonValue::unsigned(u64::from(code))))])
}
fn error(value: &CrossScheduleError) -> JsonValue {
    object([("state", text("refused")), ("reason", text(value)),
        ("refusal_code", JsonValue::unsigned(u64::from(value.refusal_code().unwrap_or(201))))])
}
fn observation(value: &FuelObservation) -> JsonValue {
    match value {
        FuelObservation::Exact(value) => object([("kind", text("exact")), ("dth_exact", ratio(*value))]),
        FuelObservation::Absent => object([("kind", text("absent"))]),
        FuelObservation::Nil(reason) => object([("kind", text("nil")), ("reason", text(reason.as_str()))]),
        FuelObservation::Withdrawn(reason) => object([("kind", text("withdrawn")), ("reason", text(reason.as_str()))]),
        FuelObservation::UnknownAccuracy => object([("kind", text("unknown_accuracy"))]),
        FuelObservation::NonFuel => object([("kind", text("non_fuel"))]),
    }
}
fn role(value: &StationRowRole) -> JsonValue {
    match value {
        StationRowRole::Fuel => object([("kind", text("fuel"))]),
        StationRowRole::DeclaredSubtotal(citation) | StationRowRole::NonFuel(citation) => object([
            ("kind", text(if matches!(value, StationRowRole::DeclaredSubtotal(_)) { "declared_subtotal" } else { "non_fuel" })),
            ("source_sha256", text(citation.source.to_hex())), ("locator", text(&citation.locator)),
        ]),
    }
}
fn station(view: &StationFuelView, counts: &mut Counts) -> JsonValue {
    counts.class(&view.class);
    object([
        ("disposition", class(&view.class)), ("page520_fuel", observation(&view.page520_fuel)),
        ("stations", JsonValue::Array(view.stations.iter().map(|row| object([
            ("id", text(row.id.as_str())), ("role", role(&row.role)), ("observation", observation(&row.observation)),
        ])).collect())),
        ("raw_station_sum_dth_exact", optional_ratio(view.raw_station_sum)),
        ("adjusted_station_sum_dth_exact", optional_ratio(view.adjusted_station_sum)),
        ("raw_delta_dth_exact", optional_ratio(view.raw_delta)), ("adjusted_delta_dth_exact", optional_ratio(view.adjusted_delta)),
        ("raw_relative_delta_exact", optional_ratio(view.raw_relative_delta)),
        ("adjusted_relative_delta_exact", optional_ratio(view.adjusted_relative_delta)),
        ("tolerance_dth_exact", optional_ratio(view.tolerance_dth)),
        ("subtotal_candidates", JsonValue::Array(view.subtotal_candidates.iter().map(|id| text(id.as_str())).collect())),
        ("excluded_subtotal", view.excluded_subtotal.as_ref().map_or(JsonValue::Null, |id| text(id.as_str()))),
    ])
}
fn line(value: Page520Line) -> &'static str { match value {
    Page520Line::Receipts => "receipts", Page520Line::DeliveriesIncludingFuel => "deliveries_including_fuel",
    Page520Line::Fuel => "fuel", Page520Line::Lauf => "filed_lauf", Page520Line::FiledTotal => "filed_total",
} }
fn annual(view: &AnnualQuarterView, counts: &mut Counts) -> JsonValue {
    counts.class(&view.class);
    object([
        ("line", text(line(view.line))), ("disposition", class(&view.class)), ("annual", observation(&view.annual)),
        ("quarters", JsonValue::Array(view.quarters.iter().map(|(quarter, value)| {
            let mut row = BTreeMap::from([("quarter".into(), JsonValue::unsigned(u64::from(*quarter)))]);
            match value {
                Ok(value) => row.extend([
                    ("state".into(), text("observed")), ("value_dth_exact".into(), ratio(value.value())),
                    ("construction".into(), text(match value.construction() {
                        FilingQuarterConstruction::Direct => "direct",
                        FilingQuarterConstruction::CompatibleYtdDifference => "compatible_ytd_difference",
                        FilingQuarterConstruction::AnnualMinusYtd => "annual_minus_ytd",
                    })),
                    ("independent_of_annual".into(), JsonValue::Bool(value.independent_of_annual())),
                ]),
                Err(error) => row.extend([
                    ("state".into(), text("unavailable")), ("reason".into(), text(error)),
                    ("refusal_code".into(), JsonValue::unsigned(u64::from(error.refusal_code().unwrap_or(201)))),
                ]),
            }
            JsonValue::Object(row)
        }).collect())),
        ("quarter_sum_dth_exact", optional_ratio(view.quarter_sum)), ("delta_dth_exact", optional_ratio(view.delta)),
        ("tolerance_dth_exact", optional_ratio(view.tolerance_dth)),
    ])
}
fn peak(view: &PeakDayView, counts: &mut Counts) -> JsonValue {
    counts.class(&view.class);
    object([
        ("disposition", class(&view.class)), ("annual_deliveries_including_fuel", observation(&view.annual_deliveries)),
        ("reported_peak_day", observation(&view.reported_peak_day)),
        ("divisor_days", JsonValue::unsigned(u64::from(view.divisor_days))),
        ("average_daily_deliveries_dth_exact", optional_ratio(view.average_daily_deliveries)),
        ("physical_capacity", object([("state", text("unsupported")), ("reason", text("reported_numbers_only"))])),
    ])
}

fn slot(value: &FilingQuarterSource, evidence: &mut BTreeSet<Digest>) -> JsonValue {
    let binding = &value.binding;
    let selected = value.selected.as_ref().map_or(JsonValue::Null, |selected| {
        evidence.insert(selected.selection_digest()); evidence.insert(selected.admission_witness());
        evidence.extend(selected.revision_witnesses().iter().copied());
        evidence.extend(selected.order_witness());
        object([
            ("fact_id", text(selected.fact().id().as_str())), ("selection_digest", text(selected.selection_digest().to_hex())),
            ("admission_witness", text(selected.admission_witness().to_hex())),
            ("revision_witnesses", JsonValue::Array(selected.revision_witnesses().iter().map(|digest| text(digest.to_hex())).collect())),
            ("material_sources", JsonValue::Array(selected.material_source_sha256s().iter().map(|source| text(source.to_hex())).collect())),
        ])
    });
    let period = match &binding.cell.period {
        FilingPeriod::Instant(at) => object([("kind", text("instant")), ("unix_seconds", integer(at.unix_seconds()))]),
        FilingPeriod::Duration(interval) => object([("kind", text("duration")),
            ("start_unix_seconds", integer(interval.start().unix_seconds())),
            ("end_unix_seconds", integer(interval.end().unix_seconds())), ("end_exclusive", JsonValue::Bool(true))]),
    };
    object([
        ("form", crate::filing_wire::form(&binding.cell.form)), ("locator", crate::filing_wire::locator(&binding.cell.locator)),
        ("period", period), ("parser", text(binding.extraction.parser.as_str())),
        ("parser_version", text(binding.extraction.parser_version.as_str())),
        ("expected_fact", binding.expected_fact.as_ref().map_or(JsonValue::Null, |id| text(id.as_str()))),
        ("source_sha256s", JsonValue::Array(binding.source_sha256s.iter().map(|source| text(source.to_hex())).collect())),
        ("selection", selected),
    ])
}

pub(crate) fn fuel_data(
    input: &CrossScheduleInput, resolved: &ResolvedCrossSchedule, context: &ViewContext<'_>,
) -> Option<(BTreeMap<String, JsonValue>, Option<u16>)> {
    let snapshot = &resolved.view.snapshot;
    let first = snapshot.cases.first()?;
    let declaration = input.fingerprint().ok()?;
    let mut evidence = BTreeSet::from([declaration]);
    let mut owner_witnesses = BTreeSet::from([snapshot.admission.witness]);
    let mut cases = Vec::new();
    let mut counts = Counts::default();
    for case in &snapshot.cases {
        let view = resolved.view.cases.get(&case.key)?;
        let stations = match &view.station_fuel {
            None => JsonValue::Null, Some(Ok(view)) => {
                let mut value = station(view, &mut counts);
                documentary_explanation(&mut value, input.explanations().get(&FuelComparisonKey {
                    case: case.key.clone(), comparison: FuelComparison::StationFuel,
                }), view.class, &mut evidence, &mut owner_witnesses);
                value
            },
            Some(Err(e)) => { counts.error(e); error(e) },
        };
        let quarters = JsonValue::Array(view.annual_quarters.iter().map(|(id, result)| {
            let result = match result { Ok(view) => {
                let mut value = annual(view, &mut counts);
                documentary_explanation(&mut value, input.explanations().get(&FuelComparisonKey {
                    case: case.key.clone(), comparison: FuelComparison::AnnualQuarters(id.clone()),
                }), view.class, &mut evidence, &mut owner_witnesses);
                value
            }, Err(e) => { counts.error(e); error(e) } };
            object([("id", text(id.as_str())), ("result", result)])
        }).collect());
        let peak = match &view.peak_day {
            None => JsonValue::Null, Some(Ok(view)) => peak(view, &mut counts),
            Some(Err(e)) => { counts.error(e); error(e) },
        };
        counts.cer(&view.cer_comparison);
        let cer = crate::fuel_cer_wire::comparison(&view.cer_comparison,
            resolved.cer_provenance.get(&case.key), &mut evidence, &mut owner_witnesses)?;
        let mut slots = BTreeMap::new();
        if let Some(stations) = &case.station_fuel {
            slots.insert("station_fuel".into(), object([
                ("page520", slot(&stations.page520_fuel, &mut evidence)),
                ("stations", JsonValue::Array(stations.stations.iter().map(|row|
                    object([("id", text(row.id.as_str())), ("role", role(&row.role)), ("source", slot(&row.source, &mut evidence))])).collect())),
            ]));
        }
        slots.insert("annual_quarters".into(), JsonValue::Array(case.annual_quarters.iter().map(|line| {
            object([
                ("id", text(line.id.as_str())), ("annual", slot(&line.annual, &mut evidence)),
                ("quarters", JsonValue::Array(line.quarters.iter().map(|quarter| {
                    owner_witnesses.insert(quarter.contract.admission.witness);
                    object([("quarter", JsonValue::unsigned(u64::from(quarter.quarter))),
                        ("sources", JsonValue::Array(quarter.inputs.sources().into_iter().map(|source| slot(source, &mut evidence)).collect()))])
                }).collect())),
            ])
        }).collect()));
        if let Some(peak) = &case.peak_day {
            slots.insert("peak_day".into(), object([
                ("page520_deliveries_including_fuel", slot(&peak.page520_deliveries_including_fuel, &mut evidence)),
                ("page518_reported_peak_day", slot(&peak.page518_reported_peak_day, &mut evidence)),
            ]));
        }
        cases.push(object([
            ("company_id", text(case.key.cid.as_str())), ("year", integer(i64::from(case.key.year))),
            ("system", text(case.key.system.as_str())), ("annual_filing_id", text(case.annual_filing_id.as_str())),
            ("annual_source_sha256", text(case.annual_source.to_hex())), ("issuer_vintage", crate::filing_wire::vintage(case.vintage)),
            ("station_fuel", stations), ("annual_quarters", quarters), ("peak_day", peak),
            ("cer_comparison", cer),
            ("source_slots", JsonValue::Object(slots)),
        ]));
    }
    let facts = resolved.sources.values().map(|source| object([
        ("fact_id", text(source.fact.id().as_str())), ("fact_digest", text(source.fact.digest().to_hex())),
        ("filing_id", text(source.fact.filing_id().as_str())), ("filing_act", text(source.fact.filing_act())),
        ("source_sha256", text(source.fact.source_sha256().to_hex())),
        ("issuer_vintage", crate::filing_wire::vintage(source.fact.key().vintage)),
        ("value", crate::filing_wire::filing_value(source.fact.value())),
        ("committed", reference(source.committed)), ("provenance", source.provenance.clone()),
    ])).collect();
    let mut data = BTreeMap::from([
        ("recipe".into(), text("cross_schedule_fuel")), ("source_evidence_schema".into(), text(crate::fuel_compute::SOURCE_SCHEMA)),
        ("engine".into(), text("fpline-regscreen::cross_schedule_fuel")), ("purpose".into(), text("reported-arithmetic")),
        ("status".into(), text("screen-only")), ("state".into(), text(counts.state())), ("assured".into(), JsonValue::Bool(false)),
        ("mapping_authority".into(), text("owner-declared")), ("independent_roster".into(), text("not-evaluated")),
        ("company_id".into(), text(first.key.cid.as_str())), ("year".into(), integer(i64::from(first.key.year))),
        ("declaration_id".into(), text(snapshot.id.as_str())), ("declaration_digest".into(), text(declaration.to_hex())),
        ("mapping_source_sha256".into(), text(snapshot.mapping_source.to_hex())),
        ("tolerance_source_sha256".into(), text(snapshot.tolerance_source.to_hex())),
        ("energy_basis".into(), text(snapshot.energy_basis.id().as_str())),
        ("reporting_utc_offset_seconds".into(), integer(i64::from(snapshot.reporting_utc_offset_seconds))),
        ("input_anchor".into(), text(snapshot.cut.anchor().as_str())), ("input_anchor_digest".into(), text(resolved.input_anchor_digest.to_hex())),
        ("cell_fil_seq".into(), JsonValue::unsigned(snapshot.cut.sequence())),
        ("decision_unix_seconds".into(), integer(snapshot.cut.at().unix_seconds())), ("vintage".into(), text("latest-at-cut")),
        ("declared_cases".into(), JsonValue::unsigned(cases.len() as u64)), ("comparison_counts".into(), counts.wire()),
        ("cases".into(), JsonValue::Array(cases)), ("filing_inputs".into(), JsonValue::Array(facts)),
        ("evidence_refs".into(), JsonValue::Array(resolved.evidence_refs.iter().copied().map(reference).collect())),
        ("evidence_digests".into(), JsonValue::Array(evidence.into_iter().map(|digest| text(digest.to_hex())).collect())),
        ("owner_interpretation_witnesses".into(), JsonValue::Array(owner_witnesses.into_iter().map(|digest| text(digest.to_hex())).collect())),
    ]);
    let digest = hash(&json::encode_object(&data).ok()?);
    data.insert("calculation_digest".into(), text(digest.to_hex()));
    data.insert("disclosure_policy_epoch".into(), JsonValue::unsigned(context.policy.epoch()));
    data.insert("disclosure_policy_digest".into(), text(context.policy.digest().to_hex()));
    Some((data, counts.refusal))
}

fn documentary_explanation(
    value: &mut JsonValue, explanation: Option<&FuelExplanation>, class: FuelScreenClass,
    evidence: &mut BTreeSet<Digest>, witnesses: &mut BTreeSet<Digest>,
) {
    let Some(explanation) = explanation else { return; };
    let JsonValue::Object(value) = value else { return; };
    evidence.insert(explanation.comparison_fingerprint);
    witnesses.insert(explanation.admission.witness);
    value.insert("explanation".into(), object([
        ("cause", text(explanation.cause.as_str())),
        ("source_sha256", text(explanation.source.to_hex())), ("locator", text(&explanation.locator)),
        ("comparison_fingerprint", text(explanation.comparison_fingerprint.to_hex())),
        ("admission_witness", text(explanation.admission.witness.to_hex())),
        ("applied", JsonValue::Bool(class == FuelScreenClass::ExplainedDocumentary(explanation.cause))),
    ]));
}
