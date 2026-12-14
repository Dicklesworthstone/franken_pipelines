//! Read-only next-period tracker projections from original forecast facts.
//! The retained source-owner document assigns forecast and policy roles;
//! quantities and rate bounds still come from selected original bytes. A
//! replay after the forecast period began never claims an original decision.
use super::{object, text};
use crate::{ServiceNode, filing_store::FilingConsumerState};
use fpline_claim::{
    FilingDecisionScope, FilingFactId, FilingFactView, FilingLocator, FilingPeriod,
    FilingQName, FilingQuery, FilingReadMode, FilingRespondent, FilingVintagePolicy,
    LegalFactId, LegalPayloadView, Projected, QueryCut, ScopeId, SourceSha256, ViewContext,
};
use fpline_core::{Digest, WorldId, hash::{hash, sha256_bytes}};
use fpline_envelope::{JsonValue, json};
use fpline_ledger::Anchor;
use fpline_ratebase::{
    census::{CensusKey, FiledDth},
    retention::{Mechanism, RetentionRow, reported_dth},
};
use fpline_tariff::{
    capture::{CaptureContext, ClauseEvidence},
    tracker::{FullLiquidationPolicy, TrackerProjectionRequest, project},
};
use fpline_time::{AvailabilityTime, CivilDate, Instant, TimeInterval};
use fpline_units::{BasisRow, Rational, Registry};

const POLICY: &str = "full_liquidation_without_interest";

#[derive(Clone, Debug)]
struct Selector {
    fact: FilingFactId,
    source: SourceSha256,
    system_axis: FilingQName,
}

#[derive(Clone, Debug)]
struct ClauseSelector {
    instrument: ScopeId,
    fact: LegalFactId,
    source: SourceSha256,
    start: usize,
    end: usize,
}

#[derive(Clone, Debug)]
struct BoundSelector { start: usize, end: usize, percent: bool }

#[derive(Clone, Debug)]
pub(super) struct ProjectionInputs {
    period: TimeInterval,
    forecast_cost: Option<Selector>,
    forecast_determinant: Option<Selector>,
    clause: ClauseSelector,
    floor: Option<BoundSelector>,
    cap: Option<BoundSelector>,
}

fn integer(value: &JsonValue) -> Option<i64> {
    let JsonValue::Number(raw) = value else { return None; };
    let value = raw.parse::<i64>().ok()?;
    (value.to_string() == *raw).then_some(value)
}

fn selector(value: &JsonValue) -> Option<Selector> {
    let JsonValue::Object(fields) = value else { return None; };
    if fields.len() != 3 { return None; }
    let JsonValue::Array(axis) = value.get("system_axis")? else { return None; };
    let [namespace, local_name] = axis.as_slice() else { return None; };
    let (namespace, local_name) = (namespace.as_str()?, local_name.as_str()?);
    if namespace.is_empty() || namespace.len() > 4096 || local_name.is_empty()
        || local_name.len() > 512 || local_name.contains(':')
        || namespace.chars().chain(local_name.chars()).any(|c| c.is_whitespace() || c.is_control())
    { return None; }
    Some(Selector {
        fact: FilingFactId::parse(value.get("fact_id")?.as_str()?).ok()?,
        source: SourceSha256::parse_hex(value.get("source_sha256")?.as_str()?).ok()?,
        system_axis: FilingQName { namespace: namespace.to_owned(), local_name: local_name.to_owned() },
    })
}

fn clause_selector(value: &JsonValue) -> Option<ClauseSelector> {
    let JsonValue::Object(fields) = value else { return None; };
    if fields.len() != 5 { return None; }
    let start = usize::try_from(integer(value.get("clause_start")?)?).ok()?;
    let end = usize::try_from(integer(value.get("clause_end")?)?).ok()?;
    if start >= end || end.checked_sub(start)? > 64 * 1024 { return None; }
    Some(ClauseSelector {
        instrument: ScopeId::parse(value.get("instrument")?.as_str()?).ok()?,
        fact: LegalFactId::parse(value.get("legal_fact")?.as_str()?).ok()?,
        source: SourceSha256::parse_hex(value.get("source_sha256")?.as_str()?).ok()?,
        start, end,
    })
}

fn bound_selector(value: &JsonValue, clause: &ClauseSelector) -> Option<BoundSelector> {
    let JsonValue::Object(fields) = value else { return None; };
    if fields.len() != 3 { return None; }
    let start = usize::try_from(integer(value.get("start")?)?).ok()?;
    let end = usize::try_from(integer(value.get("end")?)?).ok()?;
    if start < clause.start || start >= end || end > clause.end || end - start > 64 { return None; }
    Some(BoundSelector {
        start, end,
        percent: match value.get("unit")?.as_str()? {
            "fraction" => false, "percent" => true, _ => return None,
        },
    })
}

impl ProjectionInputs {
    pub(super) fn decode(value: &JsonValue) -> Option<Self> {
        let JsonValue::Object(fields) = value else { return None; };
        if fields.len() != 8 || value.get("policy")?.as_str()? != POLICY { return None; }
        let period = TimeInterval::new(
            Instant::from_unix_seconds(integer(value.get("start_unix_secs")?)?),
            Instant::from_unix_seconds(integer(value.get("end_unix_secs")?)?),
        ).ok()?;
        let read = |name| match value.get(name)? {
            JsonValue::Null => Some(None), value => selector(value).map(Some),
        };
        let forecast_cost = read("forecast_cost")?;
        let forecast_determinant = read("forecast_determinant")?;
        if let (Some(cost), Some(determinant)) = (&forecast_cost, &forecast_determinant)
            && cost.fact == determinant.fact { return None; }
        let clause = clause_selector(value.get("clause")?)?;
        let bound = |name| match value.get(name)? {
            JsonValue::Null => Some(None), value => bound_selector(value, &clause).map(Some),
        };
        Some(Self { period, forecast_cost, forecast_determinant,
            floor: bound("floor")?, cap: bound("cap")?, clause })
    }

    pub(super) fn has_operands(&self) -> bool {
        self.forecast_cost.is_some() || self.forecast_determinant.is_some()
    }
}

fn period_value(period: TimeInterval) -> JsonValue {
    object([
        ("start_unix_secs", JsonValue::Number(period.start().unix_seconds().to_string())),
        ("end_unix_secs", JsonValue::Number(period.end().unix_seconds().to_string())),
    ])
}

fn supported(fact: &FilingFactView, selector: &Selector, key: &CensusKey, period: TimeInterval) -> bool {
    let cell = &fact.key().cell;
    if fact.source_sha256() != selector.source || cell.respondent != FilingRespondent::Cid(key.cid.clone())
        || cell.period != FilingPeriod::Duration(period)
        || !fact.publication_time().available_by(period.start()) { return false; }
    let FilingLocator::Xbrl { dimensions, .. } = &cell.locator else { return false; };
    dimensions.len() == 1 && dimensions.get(&selector.system_axis) == Some(&key.system)
}

#[allow(clippy::too_many_arguments)]
fn forecast(selector: Option<&Selector>, state: Option<&FilingConsumerState>, key: &CensusKey,
    period: TimeInterval, basis: Option<&BasisRow>, cut: &QueryCut,
    context: &ViewContext<'_>) -> Result<(FiledDth, JsonValue), u16> {
    let Some(selector) = selector else { return Ok((FiledDth::Absent, JsonValue::Null)); };
    let state = state.ok_or(270_u16)?;
    let basis = basis.ok_or(270_u16)?;
    let record = state.facts.get(&selector.fact).ok_or(270_u16)?;
    let fact = &record.fact;
    if !supported(fact, selector, key, period) { return Err(270); }
    let query = FilingQuery {
        cell: fact.key().cell.clone(), parser: fact.extraction().clone(),
        policy: Some(FilingVintagePolicy::LatestAsKnownAt(cut.at())),
        mode: FilingReadMode::HistoricalPublic, cut: cut.clone(), require_fact: Some(selector.fact.clone()),
    };
    let Projected::Visible(Ok(selected)) = state.history.project(&query, context).map_err(|_| 270_u16)?
        else { return Err(270); };
    let operational_query = FilingQuery { mode: FilingReadMode::Operational, ..query.clone() };
    let Projected::Visible(Ok(operational)) = state.history.project(&operational_query, context).map_err(|_| 270_u16)?
        else { return Err(270); };
    let fact = selected.fact();
    if operational.fact().id() != fact.id() || fact.id() != &selector.fact
        || !supported(fact, selector, key, period) { return Err(270); }
    let amount = reported_dth(fact, basis).map_err(|error| error.refusal_code())?;
    let publication = match fact.publication_time() {
        AvailabilityTime::Supported(time) => object([
            ("earliest_unix_secs", JsonValue::Number(time.earliest().unix_seconds().to_string())),
            ("latest_unix_secs", JsonValue::Number(time.latest().unix_seconds().to_string())),
        ]),
        AvailabilityTime::Unknown => return Err(270),
    };
    Ok((amount, object([
        ("fact_id", text(fact.id().as_str())), ("filing_id", text(fact.filing_id().as_str())),
        ("source_sha256", text(fact.source_sha256().to_hex())),
        ("public_selection_digest", text(selected.selection_digest())),
        ("operational_selection_digest", text(operational.selection_digest())),
        ("admission_witness", text(operational.admission_witness())),
        ("issuer_vintage", crate::filing_wire::vintage(fact.key().vintage)),
        ("publication", publication), ("period", period_value(period)),
        ("basis_id", text(basis.id().as_str())),
        ("locator", crate::filing_wire::locator(&fact.key().cell.locator)),
        ("coordinate", record.provenance.get("coordinate").cloned().ok_or(270_u16)?),
        ("parser", text(fact.extraction().parser.as_str())),
        ("parser_version", text(fact.extraction().parser_version.as_str())),
        ("reported", super::line(amount)),
    ])))
}

fn bound(selector: Option<&BoundSelector>, clause: &ClauseSelector, bytes: &[u8])
    -> Result<(Option<Rational>, JsonValue), u16> {
    let Some(selector) = selector else { return Ok((None, JsonValue::Null)); };
    let fragment = |b: &u8| b.is_ascii_digit() || matches!(*b, b'.' | b'+' | b'-' | b'e' | b'E');
    if selector.start > clause.start && bytes.get(selector.start - 1).is_some_and(fragment)
        || selector.end < clause.end && bytes.get(selector.end).is_some_and(fragment) { return Err(270); }
    let value = super::capture::exact_decimal(bytes.get(selector.start..selector.end).ok_or(270_u16)?,
        selector.percent).ok_or(270_u16)?;
    Ok((Some(value), object([
        ("start", JsonValue::unsigned(selector.start as u64)),
        ("end", JsonValue::unsigned(selector.end as u64)),
        ("unit", text(if selector.percent { "percent" } else { "fraction" })),
        ("rate", super::ratio(value)),
    ])))
}

pub(super) struct ResolvedProjection {
    pub evidence: JsonValue,
    key: CensusKey,
    world: WorldId,
    term: ScopeId,
    anchor: Digest,
    decision_at: Instant,
    closed_period: TimeInterval,
    next_period: TimeInterval,
    forecast_cost: FiledDth,
    forecast_determinant: FiledDth,
    policy: FullLiquidationPolicy,
}

/// Preserve the census source's fixed-offset civil calendar. Its documented
/// offset can range through +/-14 hours in whole minutes; UTC is not assumed.
fn adjacent_annual_periods(year: i32, previous: TimeInterval, next: TimeInterval) -> bool {
    let boundary = |year: i32| -> Option<Instant> {
        Instant::from_utc(CivilDate::new(year, 1, 1).ok()?, 0, 0, 0).ok()
    };
    let Some(start) = boundary(year) else { return false; };
    let Some(offset) = previous.start().unix_seconds().checked_sub(start.unix_seconds()) else { return false; };
    if !(-14 * 3600..=14 * 3600).contains(&offset) || offset % 60 != 0 { return false; }
    let Some(next_year) = year.checked_add(1) else { return false; };
    let Some(after_next) = year.checked_add(2) else { return false; };
    let shifted = |year: i32| -> Option<Instant> { boundary(year)?.checked_add_seconds(offset).ok() };
    next.start() == previous.end()
        && Some(previous.end()) == shifted(next_year)
        && Some(next.end()) == shifted(after_next)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve(node: &ServiceNode, input: &ProjectionInputs, key: &CensusKey,
    previous_period: TimeInterval, state: Option<&FilingConsumerState>, basis: Option<&BasisRow>,
    cut: &QueryCut, context: &ViewContext<'_>, anchor: &Anchor,
    registry: &Registry, reader: &crate::FilingReader) -> Result<ResolvedProjection, u16> {
    if !adjacent_annual_periods(key.year, previous_period, input.period)
        || cut.anchor().as_str() != anchor.anchor_id.as_str() || cut.at() != anchor.record_time.supported().earliest()
    { return Err(270); }
    let term = super::capture::term(key).ok_or(201_u16)?;
    let legal_scope = FilingDecisionScope {
        context: ScopeId::parse("CELL-REG").map_err(|_| 201_u16)?, ..reader.scope.clone()
    };
    let Projected::Visible(selected) = crate::legal_store::read_legal_selection(
        &node.ledger, &node.cas, &legal_scope, &input.clause.instrument, input.period,
        registry, context, anchor, cut.at()).map_err(|_| 270_u16)? else { return Err(270); };
    let selected = selected.map_err(|_| 222_u16)?;
    let first = selected.selection.segments().first().ok_or(222_u16)?.view();
    if first.id() != input.clause.fact || !first.time().effective().contains_interval(input.period)
        || selected.selection.world() != context.viewer.world()
        || selected.selection.cut().anchor() != cut.anchor() || selected.selection.cut().at() != cut.at()
        || selected.selection.interval() != input.period
        || selected.selection.segments().iter().any(|segment|
            segment.view().id() != input.clause.fact || !segment.view().status().operative())
    { return Err(222); }
    let clause = ClauseEvidence::from_selected(first, term.clone())
        .map_err(|error| error.refusal_code().unwrap_or(201))?;
    if clause.source != input.clause.source { return Err(270); }
    let LegalPayloadView::Clause { text_sha256, .. } = first.payload() else { return Err(222); };
    let material = selected.material.get(&input.clause.fact).ok_or(270_u16)?;
    let source = material.sources.iter().find(|source|
        source.raw.source_sha256 == input.clause.source).ok_or(270_u16)?;
    if node.cas.verify_object(source.raw.cas_root).map_err(|_| 270_u16)?.total_bytes > 16 * 1024 * 1024 {
        return Err(270);
    }
    let (_, bytes) = node.cas.get_verified(source.raw.cas_root).map_err(|_| 270_u16)?;
    if hash(&bytes) != source.raw.content_digest { return Err(270); }
    let clause_bytes = bytes.get(input.clause.start..input.clause.end).ok_or(270_u16)?;
    if SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(clause_bytes)).to_hex()).map_err(|_| 201_u16)? != *text_sha256 {
        return Err(270);
    }
    let (floor, floor_source) = bound(input.floor.as_ref(), &input.clause, &bytes)?;
    let (cap, cap_source) = bound(input.cap.as_ref(), &input.clause, &bytes)?;
    let policy_source = object([
        ("policy", text(POLICY)),
        ("interpretation_basis", text("source_owner_declared_policy")),
        ("instrument", text(&input.clause.instrument)),
        ("legal_fact", text(clause.fact)), ("source_sha256", text(clause.source.to_hex())),
        ("status_witness", text(clause.witness)), ("clause_locator", text(&clause.locator)),
        ("legal_selection_digest", text(selected.selection.fingerprint())),
        ("legal_admission_witness", text(material.committed.digest)),
        ("content_digest", text(source.raw.content_digest)), ("cas_root", text(source.raw.cas_root)),
        ("clause_start", JsonValue::unsigned(input.clause.start as u64)),
        ("clause_end", JsonValue::unsigned(input.clause.end as u64)),
        ("floor", floor_source), ("cap", cap_source),
    ]);
    let source_digest = hash(&json::encode(&policy_source).map_err(|_| 201_u16)?);
    let (forecast_cost, cost_source) = forecast(input.forecast_cost.as_ref(), state, key,
        input.period, basis, cut, context)?;
    let (forecast_determinant, determinant_source) = forecast(input.forecast_determinant.as_ref(), state,
        key, input.period, basis, cut, context)?;
    let evidence = object([
        ("schema", text("fpline.tracker-projection-sources/1")),
        ("forecast_role_basis", text("source_owner_declared_forecast")),
        ("period", period_value(input.period)),
        ("decision_anchor", text(cut.anchor().as_str())),
        ("decision_unix_secs", JsonValue::Number(cut.at().unix_seconds().to_string())),
        ("prospective_at_decision", JsonValue::Bool(input.period.start() >= cut.at())),
        ("forecast_cost", cost_source), ("forecast_determinant", determinant_source),
        ("policy", policy_source),
    ]);
    Ok(ResolvedProjection {
        evidence, key: key.clone(), world: reader.scope.world.clone(), term,
        anchor: anchor.digest(), decision_at: cut.at(), closed_period: previous_period,
        next_period: input.period, forecast_cost, forecast_determinant,
        policy: FullLiquidationPolicy { clause, source_digest, floor, cap },
    })
}

impl ResolvedProjection {
    pub(super) fn render(&self, previous: &RetentionRow) -> Result<JsonValue, u16> {
        if previous.filing.key != self.key || previous.assessment.tariff_basis != Mechanism::Tracker
            || previous.tariff.as_ref().is_none_or(|basis| basis.cut != self.decision_at) { return Err(270); }
        // The previous tariff witness already binds its selected legal rate,
        // original account stocks/flows and this projection's source evidence.
        // Hash source operands here, not a rendered row containing this output.
        let inputs = object([
            ("key", crate::census_wire::key(&previous.filing.key)),
            ("filing_id", text(&previous.filing.filing_id)),
            ("filing_source_sha256", text(previous.filing.source.to_hex())),
            ("filing_publication_unix_secs", JsonValue::Number(previous.filing.published.unix_seconds().to_string())),
            ("closed_period", period_value(self.closed_period)),
            ("reported", object([
                ("receipts_16", super::line(previous.filing.receipts_16)),
                ("deliveries_30", super::line(previous.filing.deliveries_30)),
                ("lauf_32", super::line(previous.filing.lauf_32)),
                ("total_34", super::line(previous.filing.filed_total_34)),
                ("fuel_used", super::line(previous.filed.fuel_used)),
                ("retained_for_fuel", super::line(previous.filed.retained_fuel)),
                ("retained_lauf", super::line(previous.filed.retained_lauf)),
            ])),
            ("tariff_basis", previous.tariff.as_ref().map_or(JsonValue::Null, super::tariff_evidence)),
            ("actual_dth", super::amount(previous.assessment.actual_dth)),
            ("recovery_dth", super::amount(previous.assessment.retained_dth)),
            ("closing_balance_dth", super::amount(previous.assessment.tracker_balance_dth)),
            ("projection_sources", self.evidence.clone()),
        ]);
        let input_digest = hash(&json::encode(&inputs).map_err(|_| 201_u16)?);
        let result = project(TrackerProjectionRequest {
            context: CaptureContext { world: self.world.clone(), scope: self.term.clone(), at: self.next_period.start(),
                decision_at: self.decision_at, input_anchor: self.anchor, input_digest },
            closed_period: self.closed_period, next_period: self.next_period,
            opening: previous.assessment.tracker_balance_dth,
            forecast_cost: self.forecast_cost.amount(), forecast_determinant: self.forecast_determinant.amount(),
            policy: self.policy.clone(),
        }).map_err(|error| error.refusal_code().unwrap_or(201))?;
        let projection = json::parse(&fpline_formats::json::encode_sorted(&result.to_json())
            .map_err(|_| 201_u16)?).map_err(|_| 201_u16)?;
        Ok(object([
            ("schema", text("fpline.source-tracker-projection/1")),
            ("complete", JsonValue::Bool(result.view().complete())),
            ("opening_basis", text("derived_previous_tracker_balance")),
            ("sources", self.evidence.clone()), ("projection", projection),
            ("prospective_at_decision", JsonValue::Bool(result.view().prospective_at_decision)),
        ]))
    }
}

#[cfg(test)]
#[path = "projection/tests.rs"]
mod tests;
