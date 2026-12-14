//! Direct, source-selected determinants for tariff time slices and zones.
//! Each declared zone has a complete annual legal partition. A quantity is
//! consumed only at its original duration and dimensions; missing and nil
//! quantities never cause annual throughput to be allocated into a slice.
use super::{object, text};
use crate::{ServiceNode, filing_store::FilingConsumerState, legal_store::StoredLegalSelection};
use fpline_claim::{
    FilingDimensionValue, FilingFactId, FilingFactView, FilingLocator, FilingPeriod,
    FilingQName, FilingQuery, FilingReadMode, FilingRespondent, FilingVintagePolicy,
    LegalFactId, LegalPayloadView, LegalView, Projected, QueryCut, ScopeId, SourceSha256,
    ViewContext,
};
use fpline_core::{Digest, hash::{hash, sha256_bytes}};
use fpline_envelope::{JsonValue, json};
use fpline_ratebase::{census::{CensusKey, FiledDth}, retention::{Zone, Zones, reported_dth}};
use fpline_tariff::capture::{ClauseEvidence, ClauseSlice};
use fpline_time::{Instant, TimeInterval};
use fpline_units::{BasisRow, Rational};
use std::collections::{BTreeMap, BTreeSet};

const MAX_SLICES: usize = 1024;

#[derive(Clone, Debug)]
struct Selector {
    fact: FilingFactId,
    source: SourceSha256,
    system_axis: FilingQName,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ZoneSelector { axis: FilingQName, member: FilingQName }

#[derive(Clone, Debug)]
struct RateSelector {
    source: SourceSha256,
    clause_start: usize,
    clause_end: usize,
    start: usize,
    end: usize,
    percent: bool,
}

#[derive(Clone, Debug)]
struct Slice {
    id: ScopeId,
    zone_id: ScopeId,
    zone: Option<ZoneSelector>,
    period: TimeInterval,
    fact: LegalFactId,
    rate: RateSelector,
    determinant: Option<Selector>,
}

/// The retained source-owner declaration freezes which disjoint tariff zones
/// the annual sum represents. It contains selectors, never supplied amounts.
#[derive(Clone, Debug)]
pub(super) struct SliceSchedule { slices: Vec<Slice> }

fn qname(value: &JsonValue) -> Option<FilingQName> {
    let JsonValue::Array(parts) = value else { return None; };
    let [namespace, local_name] = parts.as_slice() else { return None; };
    let (namespace, local_name) = (namespace.as_str()?, local_name.as_str()?);
    if namespace.is_empty() || namespace.len() > 4096 || local_name.is_empty()
        || local_name.len() > 512 || local_name.contains(':')
        || namespace.chars().chain(local_name.chars()).any(|c| c.is_whitespace() || c.is_control())
    { return None; }
    Some(FilingQName { namespace: namespace.to_owned(), local_name: local_name.to_owned() })
}

fn selector(value: &JsonValue) -> Option<Selector> {
    let JsonValue::Object(fields) = value else { return None; };
    if fields.len() != 3 { return None; }
    Some(Selector {
        fact: FilingFactId::parse(value.get("fact_id")?.as_str()?).ok()?,
        source: SourceSha256::parse_hex(value.get("source_sha256")?.as_str()?).ok()?,
        system_axis: qname(value.get("system_axis")?)?,
    })
}

fn zone_selector(value: &JsonValue) -> Option<Option<ZoneSelector>> {
    if value == &JsonValue::Null { return Some(None); }
    let JsonValue::Object(fields) = value else { return None; };
    if fields.len() != 2 { return None; }
    Some(Some(ZoneSelector { axis: qname(value.get("axis")?)?, member: qname(value.get("member")?)? }))
}

fn integer(value: &JsonValue) -> Option<i64> {
    let JsonValue::Number(raw) = value else { return None; };
    let parsed = raw.parse::<i64>().ok()?;
    (parsed.to_string() == *raw).then_some(parsed)
}

fn rate_selector(value: &JsonValue) -> Option<RateSelector> {
    let JsonValue::Object(fields) = value else { return None; };
    if fields.len() != 6 { return None; }
    let number = |name| usize::try_from(integer(value.get(name)?)?).ok();
    let rate = RateSelector {
        source: SourceSha256::parse_hex(value.get("source_sha256")?.as_str()?).ok()?,
        clause_start: number("clause_start")?, clause_end: number("clause_end")?,
        start: number("start")?, end: number("end")?,
        percent: match value.get("unit")?.as_str()? {
            "fraction" => false, "percent" => true, _ => return None,
        },
    };
    if rate.clause_start > rate.start || rate.start >= rate.end || rate.end > rate.clause_end
        || rate.clause_end.checked_sub(rate.clause_start)? > 64 * 1024 || rate.end - rate.start > 64
    { return None; }
    Some(rate)
}

fn expanded_name(value: &FilingQName) -> JsonValue {
    JsonValue::Array(vec![text(&value.namespace), text(&value.local_name)])
}

fn zone_value(zone: Option<&ZoneSelector>) -> JsonValue {
    zone.map_or(JsonValue::Null, |zone| object([
        ("axis", expanded_name(&zone.axis)), ("member", expanded_name(&zone.member)),
    ]))
}

impl SliceSchedule {
    pub(super) fn decode(value: &JsonValue) -> Option<Self> {
        let JsonValue::Array(rows) = value else { return None; };
        if rows.is_empty() || rows.len() > MAX_SLICES { return None; }
        let mut slices = Vec::with_capacity(rows.len());
        let mut ids = BTreeSet::new();
        let mut facts = BTreeSet::new();
        let mut zone_ids = BTreeSet::new();
        let mut axis = None;
        let mut whole_system = false;
        for row in rows {
            let JsonValue::Object(fields) = row else { return None; };
            if fields.len() != 7 { return None; }
            let id = ScopeId::parse(row.get("id")?.as_str()?).ok()?;
            if !ids.insert(id.clone()) { return None; }
            let start = Instant::from_unix_seconds(integer(row.get("start_unix_secs")?)?);
            let end = Instant::from_unix_seconds(integer(row.get("end_unix_secs")?)?);
            let period = TimeInterval::new(start, end).ok()?;
            let zone = zone_selector(row.get("zone")?)?;
            match &zone {
                Some(zone) => {
                    if whole_system || axis.as_ref().is_some_and(|axis| axis != &zone.axis) { return None; }
                    axis = Some(zone.axis.clone());
                }
                None => {
                    if axis.is_some() { return None; }
                    whole_system = true;
                }
            }
            let determinant = match row.get("determinant")? {
                JsonValue::Null => None,
                value => {
                    let selector = selector(value)?;
                    if !facts.insert(selector.fact.clone())
                        || zone.as_ref().is_some_and(|zone| zone.axis == selector.system_axis)
                    { return None; }
                    Some(selector)
                }
            };
            let zone_hash = hash(&json::encode(&zone_value(zone.as_ref())).ok()?);
            let zone_id = ScopeId::parse(&format!("fuel-zone-{zone_hash}")).ok()?;
            zone_ids.insert(zone_id.clone());
            if zone_ids.len() > 256 { return None; }
            slices.push(Slice {
                id, zone_id, zone, period, determinant,
                fact: LegalFactId::parse(row.get("legal_fact")?.as_str()?).ok()?,
                rate: rate_selector(row.get("rate")?)?,
            });
        }
        slices.sort_by(|a, b| (&a.zone_id, a.period, &a.id).cmp(&(&b.zone_id, b.period, &b.id)));
        Some(Self { slices })
    }

    pub(super) fn has_operands(&self) -> bool {
        self.slices.iter().any(|slice| slice.determinant.is_some())
    }

    fn covers(&self, period: TimeInterval) -> bool {
        let mut ends = BTreeMap::new();
        for slice in &self.slices {
            if !period.contains_interval(slice.period) { return false; }
            let end = ends.entry(&slice.zone_id).or_insert(period.start());
            if *end != slice.period.start() { return false; }
            *end = slice.period.end();
        }
        !ends.is_empty() && ends.values().all(|end| *end == period.end())
    }
}

pub(super) struct ResolvedSlices {
    pub zones: Zones,
    pub clauses: Vec<ClauseSlice>,
    pub evidence: JsonValue,
    /// Compatibility pointers only. `evidence` and `clauses` contain the
    /// complete legal partition, and must accompany the annual result.
    pub primary_fact: LegalFactId,
    pub primary_source: SourceSha256,
}

fn supported(fact: &FilingFactView, selector: &Selector, slice: &Slice, key: &CensusKey) -> bool {
    let cell = &fact.key().cell;
    if fact.source_sha256() != selector.source || cell.respondent != FilingRespondent::Cid(key.cid.clone())
        || cell.period != FilingPeriod::Duration(slice.period) { return false; }
    let FilingLocator::Xbrl { dimensions, .. } = &cell.locator else { return false; };
    if dimensions.get(&selector.system_axis) != Some(&key.system) { return false; }
    match &slice.zone {
        None => dimensions.len() == 1,
        Some(zone) => dimensions.len() == 2 && zone.axis != selector.system_axis
            && dimensions.get(&zone.axis) == Some(&FilingDimensionValue::Explicit(zone.member.clone())),
    }
}

#[allow(clippy::too_many_arguments)]
fn determinant(slice: &Slice, state: Option<&FilingConsumerState>, key: &CensusKey,
    basis: Option<&BasisRow>, cut: &QueryCut, context: &ViewContext<'_>) -> Result<(FiledDth, JsonValue), u16> {
    let Some(selector) = &slice.determinant else { return Ok((FiledDth::Absent, JsonValue::Null)); };
    let state = state.ok_or(270_u16)?;
    let basis = basis.ok_or(270_u16)?;
    let record = state.facts.get(&selector.fact).ok_or(270_u16)?;
    let fact = &record.fact;
    if !supported(fact, selector, slice, key) { return Err(270); }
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
    if operational.fact().id() != selected.fact().id() { return Err(270); }
    let fact = selected.fact();
    if fact.id() != &selector.fact || !supported(fact, selector, slice, key) { return Err(270); }
    let amount = reported_dth(fact, basis).map_err(|error| error.refusal_code())?;
    if amount.amount().is_some_and(|value| value.numerator() < 0) { return Err(270); }
    let evidence = object([
        ("fact_id", text(fact.id().as_str())), ("filing_id", text(fact.filing_id().as_str())),
        ("source_sha256", text(fact.source_sha256().to_hex())),
        ("public_selection_digest", text(selected.selection_digest())),
        ("operational_selection_digest", text(operational.selection_digest())),
        ("admission_witness", text(operational.admission_witness())),
        ("issuer_vintage", crate::filing_wire::vintage(fact.key().vintage)),
        ("start_unix_secs", JsonValue::Number(slice.period.start().unix_seconds().to_string())),
        ("end_unix_secs", JsonValue::Number(slice.period.end().unix_seconds().to_string())),
        ("basis_id", text(basis.id().as_str())),
        ("locator", crate::filing_wire::locator(&fact.key().cell.locator)),
        ("coordinate", record.provenance.get("coordinate").cloned().ok_or(270_u16)?),
        ("parser", text(fact.extraction().parser.as_str())),
        ("parser_version", text(fact.extraction().parser_version.as_str())),
        ("reported", super::line(amount)),
    ]);
    Ok((amount, evidence))
}

fn rate(node: &ServiceNode, slice: &Slice, view: &LegalView,
    selected: &StoredLegalSelection, allow_negative: bool) -> Result<(Rational, JsonValue), u16> {
    let spec = &slice.rate;
    let LegalPayloadView::Clause { text_sha256, .. } = view.payload() else { return Err(222); };
    let material = selected.material.get(&view.id()).ok_or(270_u16)?;
    let source = material.sources.iter().find(|source| source.raw.source_sha256 == spec.source).ok_or(270_u16)?;
    if !view.provenance().sources.contains(&spec.source) { return Err(270); }
    if node.cas.verify_object(source.raw.cas_root).map_err(|_| 270_u16)?.total_bytes > 16 * 1024 * 1024 {
        return Err(270);
    }
    let (_, bytes) = node.cas.get_verified(source.raw.cas_root).map_err(|_| 270_u16)?;
    if hash(&bytes) != source.raw.content_digest { return Err(270); }
    let clause = bytes.get(spec.clause_start..spec.clause_end).ok_or(270_u16)?;
    let actual = SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(clause)).to_hex()).map_err(|_| 201_u16)?;
    if actual != *text_sha256 { return Err(270); }
    let fragment = |b: &u8| b.is_ascii_digit() || matches!(*b, b'.' | b'+' | b'-' | b'e' | b'E');
    if spec.start > spec.clause_start && bytes.get(spec.start - 1).is_some_and(fragment)
        || spec.end < spec.clause_end && bytes.get(spec.end).is_some_and(fragment) { return Err(270); }
    let value = super::capture::fraction(bytes.get(spec.start..spec.end).ok_or(270_u16)?, spec.percent).ok_or(270_u16)?;
    if value.numerator() < 0 && !allow_negative { return Err(270); }
    Ok((value, object([
        ("source_sha256", text(spec.source.to_hex())),
        ("content_digest", text(source.raw.content_digest)), ("cas_root", text(source.raw.cas_root)),
        ("clause_start", JsonValue::unsigned(spec.clause_start as u64)),
        ("clause_end", JsonValue::unsigned(spec.clause_end as u64)),
        ("start", JsonValue::unsigned(spec.start as u64)), ("end", JsonValue::unsigned(spec.end as u64)),
        ("unit", text(if spec.percent { "percent" } else { "fraction" })),
        ("legal_admission_witness", text(material.committed.digest)),
    ])))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve(node: &ServiceNode, schedule: &SliceSchedule, key: &CensusKey,
    period: TimeInterval, selected: &StoredLegalSelection, state: Option<&FilingConsumerState>,
    basis: Option<&BasisRow>, cut: &QueryCut, context: &ViewContext<'_>, term: &ScopeId,
    allow_negative: bool) -> Result<ResolvedSlices, u16> {
    // The native authorities have independent sequence numbers. They must
    // agree on the decision anchor and time, not on their local sequence.
    if selected.selection.world() != context.viewer.world()
        || selected.selection.cut().anchor() != cut.anchor() || selected.selection.cut().at() != cut.at()
        || selected.selection.interval() != period || !schedule.covers(period) { return Err(222); }
    let mut zones = BTreeMap::new();
    let mut clauses = Vec::with_capacity(schedule.slices.len());
    let mut witnesses = Vec::with_capacity(schedule.slices.len());
    let mut zone_roster = BTreeMap::new();
    for slice in &schedule.slices {
        // A duration fact may subdivide a legal segment, but cannot straddle
        // a change in its selected legal fact or status witness.
        let segment = selected.selection.segments().iter()
            .find(|segment| segment.interval().contains_interval(slice.period)).ok_or(222_u16)?;
        let view = segment.view();
        if view.id() != slice.fact || !view.time().effective().contains_interval(slice.period) { return Err(222); }
        let clause = ClauseEvidence::from_selected(view, term.clone())
            .map_err(|error| error.refusal_code().unwrap_or(201))?;
        if clause.source != slice.rate.source { return Err(270); }
        let (rate, rate_source) = rate(node, slice, view, selected, allow_negative)?;
        let (determinant, determinant_source) = determinant(slice, state, key, basis, cut, context)?;
        zones.insert(slice.id.clone(), Zone { rate_ref: slice.fact, rate, determinant });
        witnesses.push(object([
            ("id", text(&slice.id)), ("zone", text(&slice.zone_id)),
            ("start_unix_secs", JsonValue::Number(slice.period.start().unix_seconds().to_string())),
            ("end_unix_secs", JsonValue::Number(slice.period.end().unix_seconds().to_string())),
            ("legal_fact", text(slice.fact)), ("status_witness", text(clause.witness)),
            ("clause_locator", text(&clause.locator)),
            ("rate", super::ratio(rate)), ("rate_source", rate_source),
            ("determinant", determinant_source),
        ]));
        zone_roster.insert(slice.zone_id.clone(), zone_value(slice.zone.as_ref()));
        clauses.push(ClauseSlice { zone: slice.zone_id.clone(), period: slice.period, clause });
    }
    let primary = clauses.first().ok_or(222_u16)?;
    let primary_fact = primary.clause.fact;
    let primary_source = primary.clause.source;
    let evidence = object([
        ("schema", text("fpline.retention-source-slices/1")),
        ("coverage_basis", text("source_owner_declared_scope")),
        ("start_unix_secs", JsonValue::Number(period.start().unix_seconds().to_string())),
        ("end_unix_secs", JsonValue::Number(period.end().unix_seconds().to_string())),
        ("legal_selection_digest", text(selected.selection.fingerprint())),
        ("zones", JsonValue::Array(zone_roster.into_iter().map(|(id, selector)| object([
            ("id", text(id)), ("selector", selector),
        ])).collect())),
        ("slices", JsonValue::Array(witnesses)),
    ]);
    Ok(ResolvedSlices { zones, clauses, evidence, primary_fact, primary_source })
}

#[cfg(test)]
#[path = "slices/tests.rs"]
mod tests;
