//! Reconstruct the frozen annual Page 520 filings from their guarded CELL-FIL
//! authority, and independently read the governed enumeration and oracle.
mod raw;
mod retention;
pub(crate) use retention::Supplements;

use std::collections::{BTreeMap, BTreeSet};

use fpline_claim::{
    DisclosureForm, FilingDecisionScope, FilingFactId, FilingForm, FilingLocator,
    FilingPeriod, FilingQuery, FilingReadMode, FilingRespondent, FilingSelection, FilingVintagePolicy,
    Label, Projected, QueryCut, Restriction, SourceRestrictions, ViewContext,
};
use fpline_core::hash::hash;
use fpline_envelope::JsonValue;
use fpline_ledger::{Anchor, ContextId, ContextRef};
use fpline_ratebase::census::{
    CensusPins, CensusResult, comparison::{CensusComparison, compare_measured_census},
    source::{Page520Selections, Page520Snapshot, Page520Taxonomy},
};
use fpline_time::{AvailabilityTime, Instant};
use fpline_units::{Registry, RuntimeId};

use crate::census_capture::Page520KnownAnswer;
use crate::census_inputs::{self, CensusDocuments};
use crate::filing_store::{filing_consumer_restrictions, filing_consumer_state,
    guard_filing_consumer_scope, operationally_available};
use crate::harvest_store::{guard_source_inputs, material_binding_reference, project_source_inputs, source_input_checked_at};
use crate::ServiceNode;

fn available(node: &ServiceNode, reference: ContextRef, anchor: &Anchor, at: Instant,
    ready: &mut BTreeMap<ContextRef, bool>) -> bool {
    reference.seq <= anchor.contexts.get(&reference.context).map_or(0, |head| head.seq)
        && operationally_available(&node.ledger, reference, at, ready)
}

/// None deliberately merges hidden, unavailable, corrupt and unbound source
/// inputs. No partial denominator or failed-row identity escapes that boundary.
pub(crate) fn resolve(node: &ServiceNode, input: &Page520KnownAnswer, anchor: &Anchor,
    registry: &Registry, context: &ViewContext<'_>) -> Option<(CensusResult, CensusComparison)> {
    resolve_panel(node, input, anchor, registry, context, false)
        .map(|(result, comparison, _)| (result, comparison))
}

pub(crate) fn resolve_panel(node: &ServiceNode, input: &Page520KnownAnswer, anchor: &Anchor,
    registry: &Registry, context: &ViewContext<'_>, include_retention: bool)
    -> Option<(CensusResult, CensusComparison, Supplements)> {
    let at = anchor.record_time.supported().earliest();
    if at > context.viewer.at() || &input.scope.world != context.viewer.world() { return None; }
    let sources: Vec<_> = input.sources.iter().collect();
    let mut ready = BTreeMap::new();
    let mut source_usage = context.usage.clone();
    source_usage.sources.retain(|right, _| sources.iter().any(|source|
        source.restrictions.rights.sources().contains(right)));
    for form in [DisclosureForm::TypedValue, DisclosureForm::FreeText] {
        source_usage.form = form;
        let source_context = ViewContext { usage: &source_usage, ..*context };
        if !matches!(guard_source_inputs(&node.ledger, &sources, &source_context), Ok(Projected::Visible(()))) {
            return None;
        }
    }
    // Source-wide occurrence checks will open original XBRL bytes. Preflight
    // the actual filing and material grants under BOTH forms before any CAS read,
    // including when no selected line was admitted.
    let Projected::Visible(filing_restrictions) = filing_consumer_restrictions(
        &node.ledger, &input.scope, context, anchor, at).ok()? else { return None; };
    let mut filing_usage = context.usage.clone();
    filing_usage.sources.retain(|right, _| filing_restrictions.rights.sources().contains(right));
    filing_usage.form = DisclosureForm::FreeText;
    let raw_context = ViewContext { usage: &filing_usage, ..*context };
    for view in [context, &raw_context] {
        if !matches!(guard_filing_consumer_scope(&node.ledger, &input.scope, view, anchor, at),
            Ok(Projected::Visible(()))) { return None; }
    }
    for source in &sources {
        if !available(node, source.committed, anchor, at, &mut ready)
            || source_input_checked_at(source).ok()?.is_some_and(|time| time > at) { return None; }
        if let Some(audit) = &source.material
            && !available(node, material_binding_reference(audit).ok()?, anchor, at, &mut ready) { return None; }
    }
    let source_context = ViewContext { usage: &source_usage, ..*context };
    let Projected::Visible(verified) = project_source_inputs(&node.ledger, &node.cas, &sources, &source_context).ok()?
        else { return None; };
    let [snapshot, linkbase, tolerance, oracle] = &input.sources;
    let pins = CensusPins { snapshot: snapshot.raw.source_sha256, linkbase: linkbase.raw.source_sha256,
        tolerance_row: tolerance.raw.source_sha256 };
    let mut payloads = Vec::with_capacity(4);
    for (actual, source) in verified.iter().zip(&sources) {
        if actual.metadata.retrieved_at > at || actual.metadata.size > 16 * 1024 * 1024
            || actual.refs.iter().any(|r| !available(node, *r, anchor, at, &mut ready)) { return None; }
        let (_, bytes) = node.cas.get_verified(source.raw.cas_root).ok()?;
        if hash(&bytes) != source.raw.content_digest { return None; }
        payloads.push(bytes);
    }
    let [roster, mapping, budget, comparison] = payloads.as_slice() else { return None; };
    let documents = census_inputs::decode(roster, mapping, budget, comparison, pins, oracle.raw.source_sha256).ok()?;
    if documents.panel.cut > at { return None; }
    let Projected::Visible(state) = filing_consumer_state(&node.ledger, &node.cas, &input.scope,
        registry, context, anchor, at).ok()? else { return None; };
    let mut restrictions = state.restrictions.clone();
    for source in verified {
        restrictions = SourceRestrictions { label: restrictions.label.join(&source.restrictions.label).ok()?,
            rights: restrictions.rights.join(&source.restrictions.rights).ok()? };
    }
    let cut = QueryCut::new(RuntimeId::parse(&anchor.anchor_id).ok()?,
        anchor.contexts.get(&ContextId::CellFil)?.seq, documents.panel.cut).ok()?;
    measure(node, documents, pins, &input.scope, &state, cut, restrictions, context, include_retention)
}

#[allow(clippy::too_many_arguments)]
fn measure(node: &ServiceNode, documents: CensusDocuments, pins: CensusPins, scope: &FilingDecisionScope,
    state: &crate::filing_store::FilingConsumerState, cut: QueryCut,
    restrictions: SourceRestrictions, context: &ViewContext<'_>, include_retention: bool)
    -> Option<(CensusResult, CensusComparison, Supplements)> {
    let CensusDocuments { roster, panel, e104, concepts, system_axis, members, totals, basis,
        minutes_east_of_utc, extraction, releases } = documents;
    let canonical = Page520Taxonomy { concepts, system_axis, members };
    let mut winners = BTreeMap::new();
    for row in &roster {
        if row.published > cut.at() { continue; }
        let winner = winners.entry(&row.key).or_insert(row);
        if (row.published, &row.filing_id) > (winner.published, &winner.filing_id) { *winner = row; }
    }
    // Index by immutable source once, including other schedules in each
    // filing as existence witnesses for genuinely absent Page 520 cells.
    let mut by_source = BTreeMap::<_, Vec<_>>::new();
    for value in state.facts.values() {
        by_source.entry(value.fact.source_sha256()).or_default().push(value);
    }
    let select = |id: &FilingFactId, parser: &fpline_claim::FilingExtraction| -> Option<FilingSelection> {
        let fact = &state.facts.get(id)?.fact;
        let query = FilingQuery { cell: fact.key().cell.clone(), parser: parser.clone(),
            policy: Some(FilingVintagePolicy::LatestAsKnownAt(cut.at())),
            mode: FilingReadMode::HistoricalPublic, cut: cut.clone(), require_fact: Some(id.clone()) };
        match state.history.project(&query, context).ok()? {
            Projected::Visible(Ok(selection)) if selection.fact().id() == id => Some(selection),
            _ => None,
        }
    };
    // The owner assigns each original filing hash to a release. Selection of
    // the latest eligible vintage happens first, across all releases.
    let mut taxonomies = BTreeMap::new();
    let convention = fpline_filing::admission::PeriodConvention::FixedOffset {
        minutes_east_of_utc, authority: pins.snapshot,
    };
    let mut domains = BTreeMap::<_, BTreeMap<FilingPeriod, BTreeSet<_>>>::new();
    for row in winners.values() {
        let extraction = row.extraction.as_ref().unwrap_or(&extraction);
        let annual = fpline_cos::annual_period(row.key.year, i32::from(minutes_east_of_utc) * 60).ok()?;
        if annual.end() > row.published { return None; }
        domains.entry((row.source, &row.key.cid, &row.filing_id, extraction, row.release.as_ref())).or_default()
            .entry(FilingPeriod::Duration(annual)).or_default().insert(row.key.system.clone());
    }
    for ((source, cid, filing, parser, release_id), rows) in domains {
        let (taxonomy, schema_ref) = match release_id {
            Some(id) => {
                let release = releases.get(id)?;
                taxonomies.insert(source, &release.taxonomy);
                (&release.taxonomy, Some(release.schema_ref.as_str()))
            }
            None => (&canonical, None),
        };
        let retention = release_id.filter(|_| include_retention)
            .and_then(|id| releases.get(id)).and_then(|release| release.retention.as_ref());
        let raw_scope = raw::Scope { concepts: names(taxonomy), retention, axis: &taxonomy.system_axis,
            aliases: &taxonomy.members, convention, schema_ref };
        raw::prove(node, source, cid, filing, by_source.get(&source)?, &raw_scope, parser, &rows)?;
    }
    let mut selected = Vec::with_capacity(winners.len());
    let mut supplements = Supplements { e104, energy_basis: Some(basis.clone()), ..Supplements::default() };
    for row in winners.into_values() {
        let taxonomy = taxonomies.get(&row.source).copied().unwrap_or(&canonical);
        let names = names(taxonomy);
        let extra = row.release.as_ref().filter(|_| include_retention)
            .and_then(|id| releases.get(id)).and_then(|release| release.retention.as_ref());
        let mut supplemental: [Option<FilingSelection>; 3] = [None, None, None];
        let annual = fpline_cos::annual_period(row.key.year, i32::from(minutes_east_of_utc) * 60).ok()?;
        // The owner-selected reporting period exists even when LAUF and the
        // other annual observations are genuinely absent. Missing quantities
        // must not erase the period used to select the governing clause.
        if include_retention && !totals.contains(&row.key.system) {
            supplements.periods.insert(row.key.clone(), annual);
        }
        let period = FilingPeriod::Duration(annual);
        let records = by_source.get(&row.source)?;
        let parser = row.extraction.as_ref().unwrap_or(&extraction);
        let mut seen = BTreeSet::new();
        let mut witness = false;
        let mut lines: [Option<FilingSelection>; 4] = [None, None, None, None];
        for record in records {
            let fact = &record.fact;
            let cell = &fact.key().cell;
            if fact.filing_id() != &row.filing_id || fact.extraction() != parser
                || fact.publication_time() != AvailabilityTime::at(row.published)
                || cell.form != FilingForm::Form2 || cell.respondent != FilingRespondent::Cid(row.key.cid.clone())
                || cell.period != period { continue; }
            // Require a real public-availability proof even when every census
            // line was absent. Other systems/lines never contribute an amount.
            if !witness && select(fact.id(), parser).is_some() { witness = true; }
            let FilingLocator::Xbrl { element, dimensions, .. } = &cell.locator else { continue; };
            if dimensions.len() != 1 || dimensions.get(&taxonomy.system_axis).and_then(|raw| taxonomy.members.get(raw)) != Some(&row.key.system) {
                continue;
            }
            if let Some(i) = extra.and_then(|roles| roles.iter().position(|(_, name)| name == element)) {
                if supplemental[i].is_some() { return None; }
                let value = select(fact.id(), parser)?;
                if value.cut() != &cut || value.scope() != scope || value.mode() != FilingReadMode::HistoricalPublic {
                    return None;
                }
                supplemental[i] = Some(value);
                continue;
            }
            let Some(index) = names.iter().position(|name| *name == element) else { continue; };
            let address = record.provenance.get("address")?;
            let coordinate = record.provenance.get("coordinate")?;
            let page = address.get("page").and_then(JsonValue::as_str);
            if page != Some("520") { continue; }
            if address.get("form").and_then(JsonValue::as_str) != Some("2")
                || address.get("line").and_then(JsonValue::as_str) != Some(["16", "30", "32", "34"][index])
                || coordinate.get("kind").and_then(JsonValue::as_str) != Some("xbrl") { return None; }
            // A frozen absence cannot erase a filed amount or an explicit nil.
            if row.lines[index].as_ref() != Some(fact.id()) || !seen.insert(index) { return None; }
            lines[index] = Some(select(fact.id(), parser)?);
        }
        if !witness || lines.iter().zip(&row.lines).any(|(line, id)| line.is_some() != id.is_some()) { return None; }
        let [receipts_16, deliveries_30, lauf_32, filed_total_34] = lines;
        if let Some(roles) = extra && !totals.contains(&row.key.system) {
            supplements.collect(row, roles, supplemental, lauf_32.as_ref(), state, &basis)?;
        }
        selected.push(Page520Selections { key: row.key.clone(), filing_id: row.filing_id.clone(),
            source: row.source, published: row.published, receipts_16, deliveries_30, lauf_32, filed_total_34 });
    }
    let snapshot = Page520Snapshot { pins, cut, decision: scope.clone(),
        read_mode: FilingReadMode::HistoricalPublic, concepts: canonical.concepts,
        system_axis: canonical.system_axis, members: canonical.members, totals, basis,
        minutes_east_of_utc, restrictions, roster: selected };
    let sender = Label::new([Restriction::Internal]).ok()?;
    let Projected::Visible(Ok(measured)) = snapshot.project_with_taxonomies(&sender, context, &taxonomies).ok()? else { return None; };
    let comparison = compare_measured_census(&measured, &panel);
    Some((measured, comparison, supplements))
}

fn names(taxonomy: &Page520Taxonomy) -> [&fpline_claim::FilingQName; 4] {
    let concepts = &taxonomy.concepts;
    [&concepts.receipts_16, &concepts.deliveries_30, &concepts.lauf_32, &concepts.filed_total_34]
}
