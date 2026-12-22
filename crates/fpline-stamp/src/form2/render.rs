use std::collections::{BTreeMap, BTreeSet};

use fpline_core::hash::hash;
use fpline_registry::wording::RenderContext;
use fpline_units::Rational;

use crate::{
    AssuranceGuard, Audience, ConceptEntry, ConceptMember, Draft, DraftFlags, DraftGap,
    DraftLine, DraftPage, EditCheck, EditCheckOutcome, FilingSpec, StampError, DRAFT_WATERMARK,
};
use super::duration::{arithmetic, display_decimal};
use super::model::*;

/// Render the complete mapped Page 520 gas account without filling missing cells.
pub fn render_form2_p520(request: &Form2RenderRequest<'_>) -> Result<Draft, StampError> {
    render(request, false)
}

/// Render mapped compressor-station pages 508 and 509, with exact hour totals and
/// the independently evidenced cross-schedule fuel comparison.
pub fn render_form2_p508(request: &Form2RenderRequest<'_>) -> Result<Draft, StampError> {
    render(request, true)
}

fn render(request: &Form2RenderRequest<'_>, stations: bool) -> Result<Draft, StampError> {
    let spec = validate(request)?;
    let snapshot = request.snapshot;
    let mut pages: BTreeMap<u32, DraftPage> = BTreeMap::new();
    let mut gaps = Vec::new();
    let mut evidence_lines = Vec::new();
    let mut keys = BTreeSet::new();
    let watermark = if snapshot.shadow_books.is_some() {
        format!("{DRAFT_WATERMARK}; uncertified books")
    } else { DRAFT_WATERMARK.to_owned() };

    let mut entries: Vec<_> = request.concept_map.schedule_entries().values()
        .filter(|entry| entry.form == "2" && if stations {
            matches!(entry.page.as_str(), "508" | "509")
        } else { entry.page == "520" }).collect();
    entries.sort_by(|a, b| (&a.page, &a.line, &a.column, &a.id).cmp(&(&b.page, &b.line, &b.column, &b.id)));
    if entries.is_empty() { return Err(StampError::TaxonomyUnmapped("no mapped entries for the requested Form 2 schedule")); }
    for entry in entries {
        let page_number = entry.page.parse::<u32>().map_err(|_| bad("invalid Form 2 page"))?;
        let page = pages.entry(page_number).or_insert_with(|| DraftPage {
            page_number, schedule: format!("Form 2 Page {} ({})", entry.page,
                if stations { "Compressor Stations" } else { "Gas Account" }),
            watermark: watermark.clone(), lines: Vec::new(), rendered_notes: request.notes.clone(),
        });
        if stations {
            for station in &snapshot.stations {
                if matches_station(entry, Some(station)) {
                    emit_line(request, entry, Some(station), page, &mut gaps, &mut evidence_lines, &mut keys)?;
                }
            }
        } else {
            emit_line(request, entry, None, page, &mut gaps, &mut evidence_lines, &mut keys)?;
        }
    }
    if stations && snapshot.stations.is_empty() {
        gaps.push(DraftGap { line: "508-509/stations".into(), concept: "station roster".into(),
            reason: "NotObservable: no station roster is present".into(),
            evidence_needed: "A complete source-bound compressor-station roster at the pinned anchor".into() });
    }
    if stations && snapshot.stations.iter().any(|station|
        !evidence_lines.iter().any(|line| line.station.as_ref() == Some(station)))
    { return Err(StampError::TaxonomyUnmapped("a station context has no matching mapped fields")); }

    evidence_lines.sort_by(|a, b| (&a.line_key, &a.concept_id).cmp(&(&b.line_key, &b.concept_id)));
    let station_hours_sum = complete_station_sum(snapshot, &request.rules.station_hours_entry)?;
    let station_fuel_sum = complete_station_sum(snapshot, &request.rules.station_fuel_entry)?;
    let mut edit_checks = calculation_checks(request)?;
    edit_checks.push(fuel_check(request, station_fuel_sum)?);
    edit_checks.sort_by(|a, b| a.id.cmp(&b.id));
    let pages: Vec<_> = pages.into_values().collect();
    lint(request, spec, &pages, &gaps, &edit_checks, &evidence_lines)?;
    edit_checks.push(EditCheck {
        id: "edc_form2_wording".into(), rule_source: "IW-12 filing_draft wording rules".into(),
        lines: vec!["all".into()], outcome: EditCheckOutcome::Pass,
        detail: "Every rendered text field passed the filing-draft wording lint".into(),
    });
    let mut draft = Draft {
        id: String::new(), form: "2".into(), form_year: snapshot.form_year,
        respondent_cid: snapshot.respondent_cid.clone(),
        period_start_unix: snapshot.period.start().unix_seconds(),
        period_end_unix: snapshot.period.end().unix_seconds(),
        filing_spec_id: spec.id.clone(), rule_citation: spec.rule_citation.clone(),
        edition_date: spec.edition_date.clone(), concept_map_id: request.concept_map.id().into(),
        concept_map_version: request.concept_map.taxonomy_version().into(),
        concept_map_sha256_hex: request.concept_map.sha256_hex(), watermark,
        pages, gaps, diffs: Vec::new(), edit_checks,
        computed_total_cos: None, filed_total_cos: None, cos_residual: None,
        revenue_cos_ratio: None, pct_screen: None, ceiling_comparison: None,
        // Page 700 qualification cannot elevate a Form 2 draft.
        assurance: AssuranceGuard::m0_default(), flags: DraftFlags::new(), draft_digest: hash(&[]),
        form2: Some(Form2DraftEvidence {
            world: snapshot.world.clone(),
            anchor_id: snapshot.anchor_id.clone(), anchor_digest: snapshot.anchor_digest,
            snapshot_digest: snapshot.digest(), rules_digest: super::codec::rules_digest(request.rules),
            shadow_books: snapshot.shadow_books, rounding: format!("{:?}", request.rounding),
            renderer_version: spec.renderer_version.clone(), lines: evidence_lines,
            station_hours_sum, station_fuel_sum,
        }),
    };
    draft.draft_digest = hash(&draft.canonical_bytes());
    draft.id = format!("drf_{}", &draft.draft_digest.to_hex()[..16]);
    Ok(draft)
}

fn validate<'a>(request: &'a Form2RenderRequest<'_>) -> Result<&'a FilingSpec, StampError> {
    if !request.plug_overrides.is_empty() {
        return Err(StampError::PlugAttempt { line: request.plug_overrides.keys().next().expect("nonempty").clone(),
            detail: "Form 2 gaps and LAUF cannot be replaced by caller plugs" });
    }
    for flag in &request.requested_flag_assertions { DraftFlags::refuse_flag_assertion(flag)?; }
    if request.audience == Audience::Public {
        return Err(StampError::SocWall("Form 2 neutral snapshots are internal drafts; public release requires separate disclosure admission"));
    }
    let spec = request.spec.ok_or(StampError::MissingRuleCitation("Form 2 requires a FilingSpec"))?;
    spec.validate()?;
    let snapshot = request.snapshot;
    if spec.form != "2" || spec.form_year != snapshot.form_year
        || request.rules.form_year != snapshot.form_year
        || spec.concept_map_version != request.concept_map.taxonomy_version()
    { return Err(StampError::TaxonomyUnmapped("Form 2 form, year or taxonomy does not match the pinned snapshot")); }
    if spec.concept_map_sha256 != request.concept_map.sha256()
        || request.rules.concept_map_sha256 != request.concept_map.sha256()
    { return Err(StampError::TaxonomyUnmapped("Form 2 calculation or FilingSpec map commitment mismatch")); }
    request.concept_map.require_covers_year(snapshot.form_year)?;
    if request.rules.calculation_sha256 == [0; 32] {
        return Err(StampError::TaxonomyUnmapped("Form 2 requires a pinned calculation linkbase"));
    }
    bounded(&request.rules.rule_source, "missing Form 2 calculation source")?;
    if request.notes.len() > 1_000 { return Err(bad("too many Form 2 draft notes")); }
    for note in &request.notes { bounded(note, "invalid Form 2 draft note")?; }

    for entry in request.concept_map.schedule_entries().values().filter(|entry|
        entry.form == "2" && matches!(entry.page.as_str(), "520" | "508" | "509"))
    {
        if entry.period != "annual_duration" || entry.sign != "+" || entry.currency.is_some()
            || (entry.basis.is_none() && entry.transform != "duration_hours")
            || !matches!(entry.transform.as_str(), "decimal" | "duration_hours")
            || (entry.page == "520" && (!entry.dimensions.is_empty() || entry.transform != "decimal"))
        { return Err(StampError::TaxonomyUnmapped("unsupported Form 2 period, sign, basis, transform or account dimensions")); }
    }
    for observation in snapshot.observations.values() {
        let entry = entry(request, &observation.concept_id)?;
        if !matches!(entry.page.as_str(), "520" | "508" | "509")
            || !matches_station(entry, observation.station.as_ref())
            || (entry.page == "520") != observation.station.is_none()
            || observation.source.concept != entry.concept
            || observation.source.unit != entry.unit_output
            || entry.basis != observation.source.basis
        { return Err(StampError::TaxonomyUnmapped("Form 2 source concept, dimensions, unit or basis disagree with the shared map")); }
        if !matches!((&observation.value, entry.transform.as_str()),
            (Form2Value::Quantity(_), "decimal") | (Form2Value::Duration(_), "duration_hours"))
        { return Err(StampError::TaxonomyUnmapped("Form 2 source datatype disagrees with the mapped transform")); }
        if observation.station.is_some() && observation.value.exact()?.numerator() < 0 {
            return Err(bad("station fuel, horsepower and operating duration cannot be negative"));
        }
    }
    let gas = entry(request, &request.rules.gas_fuel_entry)?;
    let fuel = entry(request, &request.rules.station_fuel_entry)?;
    let hours = entry(request, &request.rules.station_hours_entry)?;
    if gas.page != "520" || !matches!(fuel.page.as_str(), "508" | "509")
        || !matches!(hours.page.as_str(), "508" | "509") || hours.transform != "duration_hours"
        || !matches!(hours.unit_output.as_str(), "h" | "hour" | "hours")
        || fuel.transform != "decimal" || gas.unit_output != fuel.unit_output || gas.basis != fuel.basis
        || snapshot.stations.iter().any(|s| !matches_station(fuel, Some(s)) || !matches_station(hours, Some(s)))
    { return Err(StampError::TaxonomyUnmapped("fuel/hour bindings do not cover matching units, bases and every station context")); }
    for proof in &snapshot.subtotals {
        if proof.source.concept != fuel.concept || proof.source.unit != fuel.unit_output
            || fuel.basis != proof.source.basis
        { return Err(bad("subtotal source does not identify the station fuel basis")); }
    }
    if request.rules.calculations.is_empty() || request.rules.calculations.len() > 256 {
        return Err(StampError::TaxonomyUnmapped("Form 2 requires bounded nonempty calculation relationships"));
    }
    let mut ids = BTreeSet::new();
    for calculation in &request.rules.calculations {
        if !crate::guard::is_valid_prefixed_id(&calculation.id, "edc_") || !ids.insert(&calculation.id)
            || calculation.terms.is_empty() || calculation.terms.len() > 256
        { return Err(bad("invalid or duplicate Form 2 calculation")); }
        let target = entry(request, &calculation.target)?;
        if target.page != "520" { return Err(bad("gas-account calculation target is not on Page 520")); }
        let mut terms = BTreeSet::new();
        for (id, weight) in &calculation.terms {
            let term = entry(request, id)?;
            if term.page != "520" || term.column != target.column
                || term.unit_output != target.unit_output || term.basis != target.basis
                || id == &calculation.target || !terms.insert(id) || weight.numerator() == 0
            { return Err(bad("invalid, repeated or mixed-basis gas-account calculation term")); }
        }
    }
    // These two independently listed identities are required even if the caller
    // supplies additional annual linkbase relationships. An arbitrary subset
    // must not silently omit the gas-account checks that define this renderer.
    let relationship = |target_line: &str, expected: &[(&str, i128)]| {
        request.rules.calculations.iter().any(|calculation| {
            let Some(target) = request.concept_map.entry_by_id(&calculation.target) else { return false; };
            if target.line != target_line || calculation.terms.len() != expected.len() { return false; }
            expected.iter().all(|(line, weight)| calculation.terms.iter().any(|(id, actual)|
                request.concept_map.entry_by_id(id).is_some_and(|e| e.line == *line)
                    && *actual == Rational::from_integer(*weight)))
        })
    };
    if !relationship("34", &[("30", 1), ("32", 1)])
        || !(relationship("16", &[("34", 1)]) || relationship("16", &[("30", 1), ("32", 1)])
            || relationship("32", &[("16", 1), ("30", -1)]))
    { return Err(StampError::TaxonomyUnmapped("calculation relationships omit Page 520 total or receipt balance identity")); }
    Ok(spec)
}

fn entry<'a>(request: &'a Form2RenderRequest<'_>, id: &str) -> Result<&'a ConceptEntry, StampError> {
    request.concept_map.entry_by_id(id).filter(|entry| entry.form == "2")
        .ok_or(StampError::TaxonomyUnmapped("Form 2 concept-map entry is absent"))
}

pub(super) fn matches_station(entry: &ConceptEntry, station: Option<&StationIdentity>) -> bool {
    let Some(station) = station else { return entry.dimensions.is_empty(); };
    entry.dimensions.len() == station.dimensions().len() && entry.dimensions.iter().all(|rule|
        station.dimensions().iter().any(|value| {
            rule.axis == value.axis && rule.container == value.container && match (&rule.member, &value.member) {
                (ConceptMember::Explicit(a), StationMember::Explicit(b)) => a == b,
                (ConceptMember::Typed { domain, text, excluded_texts }, StationMember::Typed { domain: actual, text: value }) =>
                    domain == actual && text.as_ref().is_none_or(|expected| expected == value) && !excluded_texts.contains(value),
                _ => false,
            }
        }))
}

#[allow(clippy::too_many_arguments)]
fn emit_line(request: &Form2RenderRequest<'_>, entry: &ConceptEntry, station: Option<&StationIdentity>,
    page: &mut DraftPage, gaps: &mut Vec<DraftGap>, evidence: &mut Vec<Form2LineEvidence>, keys: &mut BTreeSet<String>,
) -> Result<(), StampError> {
    let station = station.cloned();
    let suffix = station.as_ref().map_or(String::new(), |s| format!("/{}", s.digest().to_hex()));
    let line_key = format!("{}/{}/{}{suffix}", entry.page, entry.line, entry.column);
    if !keys.insert(line_key.clone()) { return Err(StampError::TaxonomyUnmapped("multiple map entries render the same station/schedule cell")); }
    let observation = request.snapshot.observations.get(&(entry.id.clone(), station.clone()));
    let exact_value = observation.map(|o| o.value.exact()).transpose()?;
    let rendered_value = match observation.map(|o| &o.value) {
        None => "NotObservable".into(),
        Some(Form2Value::Duration(value)) => super::format_operating_duration(super::parse_operating_duration(value)?)?,
        Some(Form2Value::Quantity(value)) => {
            let scaled = value.round_scaled(entry.scale, request.rounding).map_err(arithmetic)?;
            display_decimal(scaled.value, entry.scale)
        }
    };
    if observation.is_none() {
        gaps.push(DraftGap { line: line_key.clone(), concept: entry.concept.to_clark(),
            reason: "NotObservable: no admissible value at the pinned snapshot vintage".into(),
            evidence_needed: format!("A source-bound value for {} at this entity, period and complete station context", entry.id) });
    }
    let source = observation.map(|o| o.source.clone());
    let locator_desc = source.as_ref().map_or_else(|| "No source value".into(), |s|
        format!("{}; source_digest={}; vintage={}", s.locator, s.digest.to_hex(), s.vintage));
    page.lines.push(DraftLine {
        line: line_key.clone(), caption: entry.caption.clone(), concept: entry.concept.to_clark(),
        sign: entry.sign.clone(), scale: entry.scale, unit: entry.unit_output.clone(), amount: None,
        quantity_scalar: exact_value.filter(|value| value.denominator() == 1).map(|v| v.numerator()),
        source_fact_id: source.as_ref().map(|s| s.record_id.clone()),
        raw_token: Some(rendered_value.clone()), locator_desc,
    });
    evidence.push(Form2LineEvidence { line_key, concept_id: entry.id.clone(), station,
        exact_value, rendered_value, source });
    Ok(())
}

fn value(snapshot: &Form2Snapshot, id: &str, station: Option<&StationIdentity>) -> Result<Option<Rational>, StampError> {
    snapshot.observations.get(&(id.to_owned(), station.cloned())).map(|o| o.value.exact()).transpose()
}

fn complete_station_sum(snapshot: &Form2Snapshot, id: &str) -> Result<Option<Rational>, StampError> {
    if snapshot.stations.is_empty() { return Ok(None); }
    let mut sum = Rational::ZERO;
    for station in &snapshot.stations {
        let Some(value) = value(snapshot, id, Some(station))? else { return Ok(None); };
        sum = sum.checked_add(value).map_err(arithmetic)?;
    }
    Ok(Some(sum))
}

fn calculation_checks(request: &Form2RenderRequest<'_>) -> Result<Vec<EditCheck>, StampError> {
    let mut checks = Vec::new();
    for calculation in &request.rules.calculations {
        let target = value(request.snapshot, &calculation.target, None)?;
        let mut sum = Some(Rational::ZERO);
        let mut terms: Vec<_> = calculation.terms.iter().collect();
        terms.sort_by(|a, b| a.0.cmp(&b.0));
        for (id, weight) in terms {
            sum = match (sum, value(request.snapshot, id, None)?) {
                (Some(sum), Some(value)) => Some(sum.checked_add(value.checked_mul(*weight).map_err(arithmetic)?).map_err(arithmetic)?),
                _ => None,
            };
        }
        let (outcome, detail) = match (target, sum) {
            (Some(target), Some(sum)) => (if target == sum { EditCheckOutcome::Pass } else { EditCheckOutcome::Fail },
                format!("filing_consistency_only: target={} terms={}; values retained without correction", rat(target), rat(sum))),
            _ => (EditCheckOutcome::SkippedMissingInput, "NotObservable: missing calculation operand; no zero fill".into()),
        };
        let mut lines: Vec<_> = calculation.terms.iter().map(|(id, _)| id.clone()).collect();
        lines.push(calculation.target.clone()); lines.sort();
        checks.push(EditCheck { id: calculation.id.clone(), rule_source: request.rules.rule_source.clone(), lines, outcome, detail });
    }
    Ok(checks)
}

fn fuel_check(request: &Form2RenderRequest<'_>, sum: Option<Rational>) -> Result<EditCheck, StampError> {
    let target = value(request.snapshot, &request.rules.gas_fuel_entry, None)?;
    let (outcome, detail) = match (target, sum) {
        (Some(target), Some(sum)) if target == sum => (EditCheckOutcome::Pass, "consistent: station fuel equals Page 520 fuel on the same basis".into()),
        (Some(target), Some(sum)) => {
            let twice = target.checked_mul(Rational::from_integer(2)).map_err(arithmetic)?;
            let proven = target.is_positive() && sum == twice && proven_subtotals(request, target)?;
            (EditCheckOutcome::Fail, format!("{}: station_rows={} page520={}; original rows retained without correction",
                if proven { "cleaning_hazard" } else { "issuer_discrepancy" }, rat(sum), rat(target)))
        }
        _ => (EditCheckOutcome::SkippedMissingInput, "NotObservable: station roster or fuel operand missing; partial totals withheld".into()),
    };
    Ok(EditCheck { id: "edc_form2_cross_schedule_fuel".into(),
        rule_source: format!("{}; source-proven station subtotal membership", request.rules.rule_source),
        lines: vec![request.rules.station_fuel_entry.clone(), request.rules.gas_fuel_entry.clone()], outcome, detail })
}

fn proven_subtotals(request: &Form2RenderRequest<'_>, target: Rational) -> Result<bool, StampError> {
    let snapshot = request.snapshot;
    if snapshot.subtotals.is_empty() { return Ok(false); }
    let mut members = BTreeSet::new();
    let mut total = Rational::ZERO;
    for proof in &snapshot.subtotals {
        let Some(subtotal) = value(snapshot, &request.rules.station_fuel_entry, Some(&proof.subtotal))? else { return Ok(false); };
        let mut sum = Rational::ZERO;
        for member in &proof.members {
            if !members.insert(member) { return Ok(false); }
            let Some(amount) = value(snapshot, &request.rules.station_fuel_entry, Some(member))? else { return Ok(false); };
            sum = sum.checked_add(amount).map_err(arithmetic)?;
        }
        if sum != subtotal { return Ok(false); }
        total = total.checked_add(subtotal).map_err(arithmetic)?;
    }
    Ok(total == target && members.len() + snapshot.subtotals.len() == snapshot.stations.len())
}

fn rat(value: Rational) -> String { format!("{}/{}", value.numerator(), value.denominator()) }

fn lint(request: &Form2RenderRequest<'_>, spec: &FilingSpec, pages: &[DraftPage], gaps: &[DraftGap],
    checks: &[EditCheck], evidence: &[Form2LineEvidence],
) -> Result<(), StampError> {
    let check = |text: &str| {
        let verdict = request.wording_lint.check_text(RenderContext::FilingDraft, text);
        if let Some(finding) = verdict.findings.first() {
            let detail = format!("wording rule `{}` matched in Form 2 draft", finding.rule_id);
            let guidance = finding.replacement.clone();
            return Err(if finding.refusal_code == 618 { StampError::BannedWording { detail, guidance } }
                else { StampError::FlagAssertion { detail, guidance } });
        }
        Ok(())
    };
    for field in [&spec.rule_citation, &spec.edition_date, &spec.filer_test, &spec.due_date_rule] { check(field)?; }
    for page in pages {
        check(&page.schedule)?; check(&page.watermark)?;
        for note in &page.rendered_notes { check(note)?; }
        for line in &page.lines {
            for field in [&line.caption, &line.locator_desc, &line.unit] { check(field)?; }
            if let Some(token) = &line.raw_token { check(token)?; }
        }
    }
    for gap in gaps { check(&gap.reason)?; check(&gap.evidence_needed)?; }
    for edit in checks { check(&edit.detail)?; check(&edit.rule_source)?; }
    for line in evidence {
        if let Some(station) = &line.station {
            for dimension in station.dimensions() {
                if let StationMember::Typed { text, .. } = &dimension.member { check(text)?; }
            }
        }
    }
    Ok(())
}
