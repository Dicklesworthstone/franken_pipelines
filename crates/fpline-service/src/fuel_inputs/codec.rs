//! Versioned owner declarations, preserving selectors and original provenance.
//!
//! Neither a checksum nor a decoded capture handle grants source authority. The
//! resolver still verifies the real retained captures, complete filing scope,
//! current permissions and the requested cut before selecting any operand.
pub(crate) mod atoms;
use atoms::*;
use super::{CrossScheduleInput, FuelInputError, MAX_CAPTURE_INPUTS, validate_input};
use crate::harvest_store::{decode_source_input, encode_source_input};
use crate::fuel_cer::FuelCerInput;
use fpline_claim::{
    FilingCell, FilingExtraction, FilingFactId, FilingForm, FilingLocator,
    FilingPeriod, FilingRespondent, FilingVintage,
    filing_quarters::{FilingQuantityCoordinate, FilingQuarterBinding, FilingQuarterContract,
        FilingQuarterFamily, FilingQuarterInputs, FilingQuarterRequest, FilingQuarterSource,
        MAX_QUARTER_SOURCE_PINS},
};
use fpline_core::{Digest, hash::hash};
use fpline_envelope::{JsonValue, json};
use fpline_regscreen::cross_schedule_fuel::{
    AnnualQuarterLine, CrossScheduleCase, CrossScheduleSnapshot, FuelCaseKey,
    FuelCitation, FuelComparison, FuelComparisonKey, FuelExplanation, FuelExplanationCause,
    FuelSystemScope, Page520Line, PeakDayInputs, StationFuelInputs, MAX_FUEL_EXPLANATIONS,
    StationFuelRow, StationRowRole, MAX_FUEL_CASES, MAX_QUARTER_LINES, MAX_STATION_ROWS,
};
use fpline_time::Instant;
use std::collections::{BTreeMap, BTreeSet};

const SCHEMA_V1: &str = "fpline.cross-schedule-input/1";
const SCHEMA_V2: &str = "fpline.cross-schedule-input/2";
const SCHEMA_V3: &str = "fpline.cross-schedule-input/3";
/// Maximum canonical declaration size, including its complete material audits.
pub const MAX_CROSS_SCHEDULE_DECLARATION_BYTES: usize = json::MAX_BYTES;

fn bad() -> FuelInputError { FuelInputError::Invalid("invalid canonical cross-schedule declaration") }

fn respondent(value: &FilingRespondent) -> JsonValue {
    match value {
        FilingRespondent::Cid(cid) => object([("cid", text(cid.as_str()))]),
        FilingRespondent::Opid(opid) => object([("opid", number(opid))]),
    }
}
fn read_respondent(value: &JsonValue) -> Result<FilingRespondent, FuelInputError> {
    if let Some(cid) = value.get("cid") {
        fields(value, &["cid"])?;
        Ok(FilingRespondent::Cid(id(cid)?))
    } else {
        fields(value, &["opid"])?;
        Ok(FilingRespondent::Opid(u32_value(get(value, "opid")?)?))
    }
}
fn form(value: &FilingForm) -> JsonValue {
    match value {
        FilingForm::Form2 => text("2"), FilingForm::Form2A => text("2A"), FilingForm::Form3Q => text("3Q"),
        FilingForm::Form6 => text("6"), FilingForm::Form6Q => text("6Q"),
        FilingForm::Cer(id) => object([("cer", text(id.as_str()))]),
        FilingForm::Other(id) => object([("other", text(id.as_str()))]),
    }
}
fn read_form(value: &JsonValue) -> Result<FilingForm, FuelInputError> {
    Ok(match value.as_str() {
        Some("2") => FilingForm::Form2, Some("2A") => FilingForm::Form2A, Some("3Q") => FilingForm::Form3Q,
        Some("6") => FilingForm::Form6, Some("6Q") => FilingForm::Form6Q, Some(_) => return Err(bad()),
        None if value.get("cer").is_some() => { fields(value, &["cer"])?; FilingForm::Cer(id(get(value, "cer")?)?) },
        None => { fields(value, &["other"])?; FilingForm::Other(id(get(value, "other")?)?) },
    })
}
fn vintage(value: &FilingVintage) -> JsonValue {
    match value {
        FilingVintage::OriginallyFiled => text("original"),
        FilingVintage::Amended(revision) => object([("amended", number(revision))]),
        FilingVintage::Resubmitted(revision) => object([("resubmitted", number(revision))]),
    }
}
fn read_vintage(value: &JsonValue) -> Result<FilingVintage, FuelInputError> {
    if value.as_str() == Some("original") { return Ok(FilingVintage::OriginallyFiled); }
    if let Some(revision) = value.get("amended") {
        fields(value, &["amended"])?;
        Ok(FilingVintage::Amended(u32_value(revision)?))
    } else {
        fields(value, &["resubmitted"])?;
        Ok(FilingVintage::Resubmitted(u32_value(get(value, "resubmitted")?)?))
    }
}
fn family(value: FilingQuarterFamily) -> JsonValue {
    text(match value { FilingQuarterFamily::GasForm2 => "gas_form2", FilingQuarterFamily::GasForm2A => "gas_form2a",
        FilingQuarterFamily::OilForm6 => "oil_form6" })
}
fn read_family(value: &JsonValue) -> Result<FilingQuarterFamily, FuelInputError> {
    Ok(match string(value)? { "gas_form2" => FilingQuarterFamily::GasForm2, "gas_form2a" => FilingQuarterFamily::GasForm2A,
        "oil_form6" => FilingQuarterFamily::OilForm6, _ => return Err(bad()) })
}
fn locator(value: &FilingLocator) -> Result<JsonValue, FuelInputError> {
    Ok(match value {
        FilingLocator::PageLine { page, line, column } => object([("kind", text("page_line")),
            ("page", bounded_text(page)?), ("line", bounded_text(line)?),
            ("column", column.as_deref().map(bounded_text).transpose()?.unwrap_or(JsonValue::Null))]),
        FilingLocator::Xbrl { element, context, dimensions: axes } => object([("kind", text("xbrl")),
            ("element", name(element)?), ("context", bounded_text(context)?), ("dimensions", dimensions(axes)?)]),
        FilingLocator::XbrlText { element, context, dimensions: axes, language } => object([("kind", text("xbrl_text")),
            ("element", name(element)?), ("context", bounded_text(context)?), ("dimensions", dimensions(axes)?),
            ("language", bounded_text(language)?)]),
    })
}
fn read_locator(value: &JsonValue) -> Result<FilingLocator, FuelInputError> {
    Ok(match field(value, "kind")? {
        "page_line" => {
            fields(value, &["kind", "page", "line", "column"])?;
            FilingLocator::PageLine { page: field(value, "page")?.into(), line: field(value, "line")?.into(),
                column: optional(get(value, "column")?, |value| Ok(string(value)?.to_owned()))? }
        }
        "xbrl" => {
            fields(value, &["kind", "element", "context", "dimensions"])?;
            FilingLocator::Xbrl { element: read_name(get(value, "element")?)?, context: field(value, "context")?.into(),
                dimensions: read_dimensions(get(value, "dimensions")?)? }
        }
        "xbrl_text" => {
            fields(value, &["kind", "element", "context", "dimensions", "language"])?;
            FilingLocator::XbrlText { element: read_name(get(value, "element")?)?, context: field(value, "context")?.into(),
                dimensions: read_dimensions(get(value, "dimensions")?)?, language: field(value, "language")?.into() }
        }
        _ => return Err(bad()),
    })
}
fn coordinate(value: &FilingQuantityCoordinate) -> Result<JsonValue, FuelInputError> {
    Ok(match value {
        FilingQuantityCoordinate::PageLine { page, line, column } => object([("kind", text("page_line")),
            ("page", bounded_text(page)?), ("line", bounded_text(line)?),
            ("column", column.as_deref().map(bounded_text).transpose()?.unwrap_or(JsonValue::Null))]),
        FilingQuantityCoordinate::Xbrl { element, dimensions: axes } => object([("kind", text("xbrl")),
            ("element", name(element)?), ("dimensions", dimensions(axes)?)]),
    })
}
fn read_coordinate(value: &JsonValue) -> Result<FilingQuantityCoordinate, FuelInputError> {
    Ok(match field(value, "kind")? {
        "page_line" => {
            fields(value, &["kind", "page", "line", "column"])?;
            FilingQuantityCoordinate::PageLine { page: field(value, "page")?.into(), line: field(value, "line")?.into(),
                column: optional(get(value, "column")?, |value| Ok(string(value)?.to_owned()))? }
        }
        "xbrl" => {
            fields(value, &["kind", "element", "dimensions"])?;
            FilingQuantityCoordinate::Xbrl { element: read_name(get(value, "element")?)?,
                dimensions: read_dimensions(get(value, "dimensions")?)? }
        }
        _ => return Err(bad()),
    })
}
fn cell(value: &FilingCell) -> Result<JsonValue, FuelInputError> {
    let period = match value.period {
        FilingPeriod::Instant(at) => object([("instant", number(at.unix_seconds()))]),
        FilingPeriod::Duration(value) => object([("duration", interval(value))]),
    };
    Ok(object([("respondent", respondent(&value.respondent)), ("form", form(&value.form)),
        ("period", period), ("locator", locator(&value.locator)?)]))
}
fn read_cell(value: &JsonValue) -> Result<FilingCell, FuelInputError> {
    fields(value, &["respondent", "form", "period", "locator"])?;
    let period = get(value, "period")?;
    let period = if let Some(at) = period.get("instant") {
        fields(period, &["instant"])?;
        FilingPeriod::Instant(Instant::from_unix_seconds(integer(at)?))
    } else {
        fields(period, &["duration"])?;
        FilingPeriod::Duration(read_interval(get(period, "duration")?)?)
    };
    Ok(FilingCell { respondent: read_respondent(get(value, "respondent")?)?, form: read_form(get(value, "form")?)?,
        period, locator: read_locator(get(value, "locator")?)? })
}
pub(crate) fn selector(value: &FilingQuarterSource) -> Result<JsonValue, FuelInputError> {
    if value.selected.is_some() || !value.source_pins_are_valid() { return Err(bad()); }
    let binding = &value.binding;
    Ok(object([("binding", object([("cell", cell(&binding.cell)?),
        ("extraction", object([("parser", text(binding.extraction.parser.as_str())),
            ("parser_version", text(binding.extraction.parser_version.as_str()))])),
        ("source_sha256s", rows(&binding.source_sha256s, MAX_QUARTER_SOURCE_PINS, |value| Ok(text(value.to_hex())))?),
        ("expected_fact", binding.expected_fact.as_ref().map_or(JsonValue::Null, text))]))]))
}
pub(crate) fn read_selector(value: &JsonValue) -> Result<FilingQuarterSource, FuelInputError> {
    // No selected/value field, even null, belongs in a source declaration.
    fields(value, &["binding"])?;
    let value = get(value, "binding")?;
    fields(value, &["cell", "extraction", "source_sha256s", "expected_fact"])?;
    let extraction = get(value, "extraction")?;
    fields(extraction, &["parser", "parser_version"])?;
    let result = FilingQuarterSource { binding: FilingQuarterBinding {
        cell: read_cell(get(value, "cell")?)?, extraction: FilingExtraction {
            parser: id(get(extraction, "parser")?)?, parser_version: id(get(extraction, "parser_version")?)? },
        source_sha256s: unique(get(value, "source_sha256s")?, MAX_QUARTER_SOURCE_PINS, source)?,
        expected_fact: optional(get(value, "expected_fact")?, |value| FilingFactId::parse(string(value)?).map_err(|_| bad()))?,
    }, selected: None };
    if !result.source_pins_are_valid() { return Err(bad()); }
    Ok(result)
}
fn contract(value: &FilingQuarterContract) -> Result<JsonValue, FuelInputError> {
    Ok(object([("mapping_source", text(value.mapping_source.to_hex())), ("admission", admission(&value.admission)?),
        ("scope", scope(&value.scope)), ("cut", cut(&value.cut)), ("policy", policy(&value.policy)),
        ("respondent", respondent(&value.respondent)), ("year", number(value.year)),
        ("reporting_utc_offset_seconds", number(value.reporting_utc_offset_seconds)), ("family", family(value.family)),
        ("vintage", vintage(&value.vintage)), ("coordinate", coordinate(&value.coordinate)?), ("basis", basis(&value.basis)?)]))
}
fn read_contract(value: &JsonValue) -> Result<FilingQuarterContract, FuelInputError> {
    fields(value, &["mapping_source", "admission", "scope", "cut", "policy", "respondent", "year",
        "reporting_utc_offset_seconds", "family", "vintage", "coordinate", "basis"])?;
    Ok(FilingQuarterContract { mapping_source: source(get(value, "mapping_source")?)?, admission: read_admission(get(value, "admission")?)?,
        scope: read_scope(get(value, "scope")?)?, cut: read_cut(get(value, "cut")?)?, policy: read_policy(get(value, "policy")?)?,
        respondent: read_respondent(get(value, "respondent")?)?, year: i32_value(get(value, "year")?)?,
        reporting_utc_offset_seconds: i32_value(get(value, "reporting_utc_offset_seconds")?)?,
        family: read_family(get(value, "family")?)?, vintage: read_vintage(get(value, "vintage")?)?,
        coordinate: read_coordinate(get(value, "coordinate")?)?, basis: read_basis(get(value, "basis")?)? })
}
pub(crate) fn quarter(value: &FilingQuarterRequest) -> Result<JsonValue, FuelInputError> {
    if !(1..=4).contains(&value.quarter) { return Err(bad()); }
    let inputs = match &value.inputs {
        FilingQuarterInputs::Direct(source) => object([("kind", text("direct")), ("source", selector(source)?)]),
        FilingQuarterInputs::YtdDifference { current, previous } => object([("kind", text("ytd_difference")),
            ("current", selector(current)?), ("previous", selector(previous)?)]),
        FilingQuarterInputs::AnnualMinusYtd { annual, through_q3 } => object([("kind", text("annual_minus_ytd")),
            ("annual", selector(annual)?), ("through_q3", selector(through_q3)?)]),
    };
    Ok(object([("contract", contract(&value.contract)?), ("quarter", number(value.quarter)), ("inputs", inputs)]))
}
pub(crate) fn read_quarter(value: &JsonValue) -> Result<FilingQuarterRequest, FuelInputError> {
    fields(value, &["contract", "quarter", "inputs"])?;
    let quarter = u8::try_from(unsigned(get(value, "quarter")?)?).map_err(|_| bad())?;
    if !(1..=4).contains(&quarter) { return Err(bad()); }
    let inputs = get(value, "inputs")?;
    let inputs = match field(inputs, "kind")? {
        "direct" => { fields(inputs, &["kind", "source"])?; FilingQuarterInputs::Direct(read_selector(get(inputs, "source")?)?) },
        "ytd_difference" => {
            fields(inputs, &["kind", "current", "previous"])?;
            FilingQuarterInputs::YtdDifference { current: read_selector(get(inputs, "current")?)?, previous: read_selector(get(inputs, "previous")?)? }
        }
        "annual_minus_ytd" => {
            fields(inputs, &["kind", "annual", "through_q3"])?;
            FilingQuarterInputs::AnnualMinusYtd { annual: read_selector(get(inputs, "annual")?)?, through_q3: read_selector(get(inputs, "through_q3")?)? }
        }
        _ => return Err(bad()),
    };
    Ok(FilingQuarterRequest { contract: read_contract(get(value, "contract")?)?, quarter, inputs })
}
fn citation(value: &FuelCitation) -> Result<JsonValue, FuelInputError> {
    Ok(object([("source", text(value.source.to_hex())), ("locator", bounded_text(&value.locator)?)]))
}
fn read_citation(value: &JsonValue) -> Result<FuelCitation, FuelInputError> {
    fields(value, &["source", "locator"])?;
    Ok(FuelCitation { source: source(get(value, "source")?)?, locator: field(value, "locator")?.into() })
}
fn stations(value: &StationFuelInputs) -> Result<JsonValue, FuelInputError> {
    Ok(object([("page520_fuel", selector(&value.page520_fuel)?),
        ("stations", rows(sorted(&value.stations, MAX_STATION_ROWS, |row| row.id.clone())?, MAX_STATION_ROWS, |row| {
            let role = match &row.role {
                StationRowRole::Fuel => text("fuel"),
                StationRowRole::DeclaredSubtotal(value) => object([("declared_subtotal", citation(value)?)]),
                StationRowRole::NonFuel(value) => object([("non_fuel", citation(value)?)]),
            };
            Ok(object([("id", text(row.id.as_str())), ("role", role), ("source", selector(&row.source)?)]))
        })?)]))
}
fn read_stations(value: &JsonValue) -> Result<StationFuelInputs, FuelInputError> {
    fields(value, &["page520_fuel", "stations"])?;
    let stations = array(get(value, "stations")?, MAX_STATION_ROWS)?.iter().map(|row| {
        fields(row, &["id", "role", "source"])?;
        let role = get(row, "role")?;
        let role = if role.as_str() == Some("fuel") { StationRowRole::Fuel }
            else if let Some(citation) = role.get("declared_subtotal") {
                fields(role, &["declared_subtotal"])?; StationRowRole::DeclaredSubtotal(read_citation(citation)?)
            } else { fields(role, &["non_fuel"])?; StationRowRole::NonFuel(read_citation(get(role, "non_fuel")?)?) };
        Ok(StationFuelRow { id: id(get(row, "id")?)?, role, source: read_selector(get(row, "source")?)? })
    }).collect::<Result<Vec<_>, FuelInputError>>()?;
    Ok(StationFuelInputs { page520_fuel: read_selector(get(value, "page520_fuel")?)?, stations })
}
fn annual_line(value: &AnnualQuarterLine) -> Result<JsonValue, FuelInputError> {
    Ok(object([("id", text(value.id.as_str())),
        ("line", text(match value.line { Page520Line::Receipts => "receipts", Page520Line::DeliveriesIncludingFuel => "deliveries_including_fuel",
            Page520Line::Fuel => "fuel", Page520Line::Lauf => "lauf", Page520Line::FiledTotal => "filed_total" })),
        ("annual", selector(&value.annual)?),
        ("quarters", rows(sorted(&value.quarters, 4, |quarter| quarter.quarter)?, 4, quarter)?)]))
}
fn read_annual_line(value: &JsonValue) -> Result<AnnualQuarterLine, FuelInputError> {
    fields(value, &["id", "line", "annual", "quarters"])?;
    let quarters = array(get(value, "quarters")?, 4)?.iter().map(read_quarter).collect::<Result<Vec<_>, _>>()?;
    Ok(AnnualQuarterLine { id: id(get(value, "id")?)?, line: match field(value, "line")? {
        "receipts" => Page520Line::Receipts, "deliveries_including_fuel" => Page520Line::DeliveriesIncludingFuel,
        "fuel" => Page520Line::Fuel, "lauf" => Page520Line::Lauf, "filed_total" => Page520Line::FiledTotal, _ => return Err(bad()),
    }, annual: read_selector(get(value, "annual")?)?, quarters: quarters.try_into().map_err(|_| bad())? })
}
fn peak(value: &PeakDayInputs) -> Result<JsonValue, FuelInputError> {
    Ok(object([("page520_deliveries_including_fuel", selector(&value.page520_deliveries_including_fuel)?),
        ("page518_reported_peak_day", selector(&value.page518_reported_peak_day)?)]))
}
fn read_peak(value: &JsonValue) -> Result<PeakDayInputs, FuelInputError> {
    fields(value, &["page520_deliveries_including_fuel", "page518_reported_peak_day"])?;
    Ok(PeakDayInputs { page520_deliveries_including_fuel: read_selector(get(value, "page520_deliveries_including_fuel")?)?,
        page518_reported_peak_day: read_selector(get(value, "page518_reported_peak_day")?)? })
}
fn case(value: &CrossScheduleCase) -> Result<JsonValue, FuelInputError> {
    let system = match &value.system {
        FuelSystemScope::LegacyPageLines => text("legacy_page_lines"),
        FuelSystemScope::Xbrl { system_axis, system_member, station_axis } => object([("system_axis", name(system_axis)?),
            ("system_member", dimension(system_member)?), ("station_axis", name(station_axis)?)]),
    };
    Ok(object([("key", object([("cid", text(value.key.cid.as_str())), ("year", number(value.key.year)), ("system", text(value.key.system.as_str()))])),
        ("system", system), ("family", family(value.family)), ("vintage", vintage(&value.vintage)),
        ("annual_filing_id", text(value.annual_filing_id.as_str())), ("annual_source", text(value.annual_source.to_hex())),
        ("station_fuel", encode_optional(value.station_fuel.as_ref(), stations)?),
        ("annual_quarters", rows(sorted(&value.annual_quarters, MAX_QUARTER_LINES, |line| line.id.clone())?, MAX_QUARTER_LINES, annual_line)?),
        ("peak_day", encode_optional(value.peak_day.as_ref(), peak)?)]))
}
fn read_case(value: &JsonValue) -> Result<CrossScheduleCase, FuelInputError> {
    fields(value, &["key", "system", "family", "vintage", "annual_filing_id", "annual_source", "station_fuel", "annual_quarters", "peak_day"])?;
    let key = get(value, "key")?;
    fields(key, &["cid", "year", "system"])?;
    let system = get(value, "system")?;
    let system = if system.as_str() == Some("legacy_page_lines") { FuelSystemScope::LegacyPageLines } else {
        fields(system, &["system_axis", "system_member", "station_axis"])?;
        FuelSystemScope::Xbrl { system_axis: read_name(get(system, "system_axis")?)?, system_member: read_dimension(get(system, "system_member")?)?,
            station_axis: read_name(get(system, "station_axis")?)? }
    };
    Ok(CrossScheduleCase { key: FuelCaseKey { cid: id(get(key, "cid")?)?, year: i32_value(get(key, "year")?)?, system: id(get(key, "system")?)? },
        system, family: read_family(get(value, "family")?)?, vintage: read_vintage(get(value, "vintage")?)?,
        annual_filing_id: id(get(value, "annual_filing_id")?)?, annual_source: source(get(value, "annual_source")?)?,
        station_fuel: optional(get(value, "station_fuel")?, read_stations)?,
        annual_quarters: array(get(value, "annual_quarters")?, MAX_QUARTER_LINES)?.iter().map(read_annual_line).collect::<Result<Vec<_>, _>>()?,
        peak_day: optional(get(value, "peak_day")?, read_peak)? })
}
fn snapshot(value: &CrossScheduleSnapshot) -> Result<JsonValue, FuelInputError> {
    Ok(object([("id", text(value.id.as_str())), ("mapping_source", text(value.mapping_source.to_hex())),
        ("tolerance_source", text(value.tolerance_source.to_hex())), ("admission", admission(&value.admission)?),
        ("decision", scope(&value.decision)), ("cut", cut(&value.cut)), ("policy", policy(&value.policy)),
        ("reporting_utc_offset_seconds", number(value.reporting_utc_offset_seconds)), ("energy_basis", basis(&value.energy_basis)?),
        ("cases", rows(sorted(&value.cases, MAX_FUEL_CASES, |case| case.key.clone())?, MAX_FUEL_CASES, case)?)]))
}
fn read_snapshot(value: &JsonValue) -> Result<CrossScheduleSnapshot, FuelInputError> {
    fields(value, &["id", "mapping_source", "tolerance_source", "admission", "decision", "cut", "policy",
        "reporting_utc_offset_seconds", "energy_basis", "cases"])?;
    Ok(CrossScheduleSnapshot { id: id(get(value, "id")?)?, mapping_source: source(get(value, "mapping_source")?)?,
        tolerance_source: source(get(value, "tolerance_source")?)?, admission: read_admission(get(value, "admission")?)?,
        decision: read_scope(get(value, "decision")?)?, cut: read_cut(get(value, "cut")?)?, policy: read_policy(get(value, "policy")?)?,
        reporting_utc_offset_seconds: i32_value(get(value, "reporting_utc_offset_seconds")?)?, energy_basis: read_basis(get(value, "energy_basis")?)?,
        cases: array(get(value, "cases")?, MAX_FUEL_CASES)?.iter().map(read_case).collect::<Result<Vec<_>, _>>()? })
}
/// Complete CER owner input identity, shared with the declaration fingerprint.
/// Canonical case order is independent of the original owner's insertion order.
pub(crate) fn cer_declarations(values: &BTreeMap<FuelCaseKey, FuelCerInput>) -> Result<JsonValue, FuelInputError> {
    rows(values, MAX_FUEL_CASES, |(key, input)| Ok(object([
        ("key", object([("cid", text(key.cid.as_str())), ("year", number(key.year)), ("system", text(key.system.as_str()))])),
        ("input", crate::fuel_cer::codec::encode_input(input)?),
    ])))
}
fn read_cer_declarations(value: &JsonValue) -> Result<BTreeMap<FuelCaseKey, FuelCerInput>, FuelInputError> {
    let mut result = BTreeMap::new();
    for row in array(value, MAX_FUEL_CASES)? {
        fields(row, &["key", "input"])?;
        let key = get(row, "key")?;
        fields(key, &["cid", "year", "system"])?;
        let key = FuelCaseKey { cid: id(get(key, "cid")?)?, year: i32_value(get(key, "year")?)?, system: id(get(key, "system")?)? };
        if result.insert(key, crate::fuel_cer::codec::decode_input(get(row, "input")?)?).is_some() { return Err(bad()); }
    }
    // Empty CER maps have exactly the existing /1 spelling and identity.
    if result.is_empty() { return Err(bad()); }
    Ok(result)
}
fn payload(value: &CrossScheduleInput) -> Result<JsonValue, FuelInputError> {
    validate_input(value).map_err(FuelInputError::Invalid)?;
    let mut values: BTreeMap<_, _> = [("snapshot", snapshot(&value.snapshot)?), ("sender_taint", label(&value.sender_taint)?),
        ("mapping_capture", encode_source_input(&value.mapping)?), ("tolerance_capture", encode_source_input(&value.tolerance)?),
        ("evidence", rows(sorted(&value.evidence, MAX_CAPTURE_INPUTS - 2,
            |source| (source.raw.source_sha256, source.committed))?, MAX_CAPTURE_INPUTS - 2,
            |source| encode_source_input(source).map_err(Into::into))?),
        ("fingerprint", text(value.fingerprint()?))].into_iter().map(|(key, value)| (key.into(), value)).collect();
    if !value.cer.is_empty() { values.insert("cer".into(), cer_declarations(&value.cer)?); }
    if !value.explanations.is_empty() { values.insert("explanations".into(), explanation_declarations(&value.explanations)?); }
    Ok(JsonValue::Object(values))
}
fn read_payload(value: &JsonValue, with_cer: bool, with_explanations: bool) -> Result<CrossScheduleInput, FuelInputError> {
    let mut keys = vec!["snapshot", "sender_taint", "mapping_capture", "tolerance_capture", "evidence", "fingerprint"];
    if with_cer { keys.push("cer"); }
    if with_explanations { keys.push("explanations"); }
    fields(value, &keys)?;
    let restored = CrossScheduleInput { snapshot: read_snapshot(get(value, "snapshot")?)?, sender_taint: read_label(get(value, "sender_taint")?)?,
        mapping: decode_source_input(get(value, "mapping_capture")?)?, tolerance: decode_source_input(get(value, "tolerance_capture")?)?,
        evidence: array(get(value, "evidence")?, MAX_CAPTURE_INPUTS - 2)?.iter().map(decode_source_input).collect::<Result<Vec<_>, _>>()?,
        cer: if with_cer { read_cer_declarations(get(value, "cer")?)? } else { BTreeMap::new() },
        explanations: if with_explanations { read_explanation_declarations(get(value, "explanations")?)? } else { BTreeMap::new() } };
    if restored.fingerprint()? != digest(get(value, "fingerprint")?)? { return Err(bad()); }
    Ok(restored)
}

/// Encode a complete owner declaration, including retained source permissions.
/// Set-like rosters and evidence are sorted; duplicates and selected operands are
/// refused. This does not independently qualify the owner's source interpretation.
pub fn encode_cross_schedule_input(value: &CrossScheduleInput) -> Result<Vec<u8>, FuelInputError> {
    let payload = payload(value)?;
    // Round-trip every public typed field through the same bounded boundary.
    // The complete fingerprint permits order normalization without losing data.
    let restored = read_payload(&payload, !value.cer.is_empty(), !value.explanations.is_empty())?;
    if restored.fingerprint()? != value.fingerprint()? { return Err(bad()); }
    let checksum = hash(&json::encode(&payload).map_err(|_| bad())?);
    let schema = if !value.explanations.is_empty() { SCHEMA_V3 } else if value.cer.is_empty() { SCHEMA_V1 } else { SCHEMA_V2 };
    json::encode(&object([("schema", text(schema)), ("checksum", text(checksum)), ("payload", payload)])).map_err(|_| bad())
}

/// Restore canonical declaration data only. Source, admission, material and
/// disclosure authority are verified by the service at the operational cut.
/// Unknown fields, alternate byte spellings and integrity mismatches fail closed.
pub fn decode_cross_schedule_input(bytes: &[u8]) -> Result<CrossScheduleInput, FuelInputError> {
    if bytes.len() > MAX_CROSS_SCHEDULE_DECLARATION_BYTES { return Err(bad()); }
    let value = json::parse(bytes).map_err(|_| bad())?;
    fields(&value, &["schema", "checksum", "payload"])?;
    let payload = get(&value, "payload")?;
    let (with_cer, with_explanations) = match field(&value, "schema")? {
        SCHEMA_V1 => (false, false), SCHEMA_V2 => (true, false),
        SCHEMA_V3 => (payload.get("cer").is_some(), true), _ => return Err(bad()),
    };
    if hash(&json::encode(payload).map_err(|_| bad())?) != digest(get(&value, "checksum")?)? { return Err(bad()); }
    let restored = read_payload(payload, with_cer, with_explanations)?;
    if encode_cross_schedule_input(&restored)? != bytes { return Err(bad()); }
    Ok(restored)
}

pub(crate) fn explanation_declarations(values: &BTreeMap<FuelComparisonKey, FuelExplanation>) -> Result<JsonValue, FuelInputError> {
    rows(values.iter(), MAX_FUEL_EXPLANATIONS, |(key, value)| {
        value.validate()?;
        let comparison = match &key.comparison {
            FuelComparison::StationFuel => text("station_fuel"),
            FuelComparison::AnnualQuarters(id) => object([("annual_quarters", text(id.as_str()))]),
        };
        Ok(object([
            ("case", object([("cid", text(key.case.cid.as_str())), ("year", number(key.case.year)), ("system", text(key.case.system.as_str()))])),
            ("comparison", comparison), ("cause", text(value.cause.as_str())),
            ("comparison_fingerprint", text(value.comparison_fingerprint)), ("source", text(value.source.to_hex())),
            ("locator", bounded_text(&value.locator)?), ("admission", admission(&value.admission)?),
        ]))
    })
}

fn read_explanation_declarations(value: &JsonValue) -> Result<BTreeMap<FuelComparisonKey, FuelExplanation>, FuelInputError> {
    let mut values = BTreeMap::new();
    for row in array(value, MAX_FUEL_EXPLANATIONS)? {
        fields(row, &["case", "comparison", "cause", "comparison_fingerprint", "source", "locator", "admission"])?;
        let case = get(row, "case")?; fields(case, &["cid", "year", "system"])?;
        let comparison = get(row, "comparison")?;
        let comparison = if comparison.as_str() == Some("station_fuel") { FuelComparison::StationFuel }
            else { fields(comparison, &["annual_quarters"])?; FuelComparison::AnnualQuarters(id(get(comparison, "annual_quarters")?)?) };
        let key = FuelComparisonKey { case: FuelCaseKey { cid: id(get(case, "cid")?)?, year: i32_value(get(case, "year")?)?,
            system: id(get(case, "system")?)? }, comparison };
        let explanation = FuelExplanation {
            cause: match field(row, "cause")? { "mid_year_system_change" => FuelExplanationCause::MidYearSystemChange,
                "footnoted_reclassification" => FuelExplanationCause::FootnotedReclassification,
                "documented_line_convention" => FuelExplanationCause::DocumentedLineConvention, _ => return Err(bad()) },
            comparison_fingerprint: digest(get(row, "comparison_fingerprint")?)?, source: source(get(row, "source")?)?,
            locator: field(row, "locator")?.to_owned(), admission: read_admission(get(row, "admission")?)?,
        };
        explanation.validate()?;
        if values.insert(key, explanation).is_some() { return Err(bad()); }
    }
    if values.is_empty() { return Err(bad()); }
    Ok(values)
}
