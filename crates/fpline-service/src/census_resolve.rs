//! Reconstruct the frozen annual Page 520 filings from their guarded CELL-FIL
//! authority, and independently read the governed enumeration and oracle.
mod raw;

use std::collections::{BTreeMap, BTreeSet};

use fpline_claim::{
    DisclosureForm, FilingDecisionScope, FilingFactId, FilingForm, FilingLocator,
    FilingPeriod, FilingQuery, FilingReadMode, FilingRespondent, FilingSelection, FilingVintagePolicy,
    Label, Projected, QueryCut, Restriction, SourceRestrictions, ViewContext,
};
use fpline_core::hash::hash;
use fpline_envelope::JsonValue;
use fpline_ledger::{Anchor, ContextId};
use fpline_ratebase::census::{
    CensusPins, CensusResult, comparison::{CensusComparison, compare_measured_census},
    source::{Page520Selections, Page520Snapshot, Page520Taxonomy},
};
use fpline_time::AvailabilityTime;
use fpline_units::{Registry, RuntimeId};

use crate::census_capture::Page520KnownAnswer;
use crate::census_inputs::{self, CensusDocuments};
use crate::filing_store::{filing_consumer_state, guard_filing_consumer_scope};
use crate::harvest_store::{guard_source_inputs, project_source_inputs, reference_at_cut, source_at_cut};
use crate::ServiceNode;

/// None deliberately merges hidden, unavailable, corrupt and unbound source
/// inputs. No partial denominator or failed-row identity escapes that boundary.
pub(crate) fn resolve(node: &ServiceNode, input: &Page520KnownAnswer, anchor: &Anchor,
    registry: &Registry, context: &ViewContext<'_>) -> Option<(CensusResult, CensusComparison)> {
    resolve_with(node, input, anchor, registry, context,
        #[cfg(feature = "m1")]
        None)
}

pub(crate) fn resolve_with(node: &ServiceNode, input: &Page520KnownAnswer, anchor: &Anchor,
    registry: &Registry, context: &ViewContext<'_>,
    #[cfg(feature = "m1")] mut retention: Option<&mut crate::retention::Panel>,
) -> Option<(CensusResult, CensusComparison)> {
    let at = anchor.record_time.supported().earliest();
    if at > context.viewer.at() || &input.scope.world != context.viewer.world() { return None; }
    let sources: Vec<_> = input.sources.iter().collect();
    #[cfg(feature = "m1")]
    let manifest = input.fuel_manifest.as_ref().filter(|_| retention.is_some());
    #[cfg(feature = "m1")]
    let sources: Vec<_> = sources.into_iter().chain(manifest.into_iter().flat_map(|m| m.inputs())).collect();
    let mut ready = BTreeMap::new();
    let mut source_usage = context.usage.clone();
    source_usage.sources.retain(|right, _| sources.iter().any(|source|
        source.restrictions.rights.sources().contains(right)));
    for form in [DisclosureForm::TypedValue, DisclosureForm::FreeText] {
        source_usage.form = form;
        let source_context = ViewContext { usage: &source_usage, ..*context };
        for group in sources.chunks(16) {
            if !matches!(guard_source_inputs(&node.ledger, group, &source_context), Ok(Projected::Visible(()))) {
                return None;
            }
        }
    }
    // Source-wide occurrence checks will open original XBRL bytes. Preflight
    // the actual filing and material grants under BOTH forms before any CAS read,
    // including when no selected line was admitted.
    let mut filing_usage = context.usage.clone();
    filing_usage.form = DisclosureForm::FreeText;
    let raw_context = ViewContext { usage: &filing_usage, ..*context };
    for view in [context, &raw_context] {
        if !matches!(guard_filing_consumer_scope(&node.ledger, &input.scope, view, anchor, at),
            Ok(Projected::Visible(()))) { return None; }
    }
    for source in &sources {
        if !source_at_cut(&node.ledger, source, anchor, at, &mut ready).ok()? { return None; }
    }
    let source_context = ViewContext { usage: &source_usage, ..*context };
    let mut verified = Vec::with_capacity(sources.len());
    for group in sources.chunks(16) {
        let Projected::Visible(batch) = project_source_inputs(&node.ledger, &node.cas, group, &source_context).ok()?
            else { return None; };
        for actual in &batch {
            if actual.metadata.retrieved_at > at
                || actual.refs.iter().any(|r| !reference_at_cut(&node.ledger, *r, anchor, at, &mut ready)) { return None; }
        }
        verified.extend(batch);
    }
    let [snapshot, linkbase, tolerance, oracle] = &input.sources;
    let pins = CensusPins { snapshot: snapshot.raw.source_sha256, linkbase: linkbase.raw.source_sha256,
        tolerance_row: tolerance.raw.source_sha256 };
    let mut payloads = Vec::with_capacity(4);
    for (actual, source) in verified.iter().zip(&input.sources) {
        if actual.metadata.size > 16 * 1024 * 1024 { return None; }
        let (_, bytes) = node.cas.get_verified(source.raw.cas_root).ok()?;
        if hash(&bytes) != source.raw.content_digest { return None; }
        payloads.push(bytes);
    }
    let [roster, mapping, budget, comparison] = payloads.as_slice() else { return None; };
    let documents = census_inputs::decode(roster, mapping, budget, comparison, pins, oracle.raw.source_sha256).ok()?;
    if documents.panel.cut > at { return None; }
    #[cfg(feature = "m1")]
    if let (Some(review), Some(output)) = (manifest, retention.as_deref_mut()) {
        output.review = Some(review.resolve(&node.cas, roster, &verified[input.sources.len()..])?);
    }
    let Projected::Visible(state) = filing_consumer_state(&node.ledger, &node.cas, &input.scope,
        registry, context, anchor, at).ok()? else { return None; };
    let mut restrictions = state.restrictions.clone();
    for source in verified {
        restrictions = restrictions.join(&source.restrictions).ok()?;
    }
    let cut = QueryCut::new(RuntimeId::parse(&anchor.anchor_id).ok()?,
        anchor.contexts.get(&ContextId::CellFil)?.seq, documents.panel.cut).ok()?;
    measure(node, documents, pins, &input.scope, &state, cut, restrictions, context,
        #[cfg(feature = "m1")]
        retention)
}

#[allow(clippy::too_many_arguments)]
fn measure(node: &ServiceNode, documents: CensusDocuments, pins: CensusPins, scope: &FilingDecisionScope,
    state: &crate::filing_store::FilingConsumerState, cut: QueryCut,
    restrictions: SourceRestrictions, context: &ViewContext<'_>,
    #[cfg(feature = "m1")] mut retention: Option<&mut crate::retention::Panel>,
) -> Option<(CensusResult, CensusComparison)> {
    let CensusDocuments { roster, panel, concepts, system_axis, members, totals, basis,
        #[cfg(feature = "m1")]
        fuel,
        #[cfg(feature = "m1")]
        synthetic_replay,
        minutes_east_of_utc, extraction, releases } = documents;
    let canonical = Page520Taxonomy { concepts, system_axis, members };
    #[cfg(feature = "m1")]
    if let Some(output) = retention.as_deref_mut() {
        output.synthetic_replay = synthetic_replay;
    }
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
        let concepts = raw::LINES.into_iter().zip(names(taxonomy));
        #[cfg(feature = "m1")]
        let concepts = concepts.chain(retention.as_ref().and_then(|_| fuel.get(&release_id.cloned()))
            .into_iter().flatten().map(|(line, name)| (line.as_str(), name)));
        let raw_scope = raw::Scope { concepts: concepts.collect(), axis: &taxonomy.system_axis,
            #[cfg(feature = "m1")]
            synthetic_replay: retention.is_some() && synthetic_replay,
            aliases: &taxonomy.members, convention, schema_ref };
        raw::prove(node, source, cid, filing, by_source.get(&source)?, &raw_scope, parser, &rows)?;
    }
    let mut selected = Vec::with_capacity(winners.len());
    for row in winners.into_values() {
        let taxonomy = taxonomies.get(&row.source).copied().unwrap_or(&canonical);
        let names = names(taxonomy);
        let annual = fpline_cos::annual_period(row.key.year, i32::from(minutes_east_of_utc) * 60).ok()?;
        let period = FilingPeriod::Duration(annual);
        let records = by_source.get(&row.source)?;
        let parser = row.extraction.as_ref().unwrap_or(&extraction);
        let mut seen = BTreeSet::new();
        let mut witness = false;
        #[cfg(feature = "m1")]
        let mut fuel_row = retention.as_deref_mut().map(|output|
            output.start(&row.key, fuel.get(&row.release)));
        let mut lines: [Option<FilingSelection>; 4] = [None, None, None, None];
        for record in records {
            let fact = &record.fact;
            let cell = &fact.key().cell;
            if fact.filing_id() != &row.filing_id || fact.extraction() != parser
                || cell.form != FilingForm::Form2 || cell.respondent != FilingRespondent::Cid(row.key.cid.clone())
                || cell.period != period { continue; }
            let published = fact.publication_time() == AvailabilityTime::at(row.published);
            // Require a real public-availability proof even when every census
            // line was absent. Other systems/lines never contribute an amount.
            if published && !witness && select(fact.id(), parser).is_some() { witness = true; }
            let FilingLocator::Xbrl { element, dimensions, .. } = &cell.locator else { continue; };
            if dimensions.len() != 1 || dimensions.get(&taxonomy.system_axis).and_then(|raw| taxonomy.members.get(raw)) != Some(&row.key.system) {
                continue;
            }
            #[cfg(feature = "m1")]
            if let Some(output) = fuel_row.as_mut()
                && let Some(slot) = output.slot(element, names[1], names[2]) {
                if !published { return None; }
                output.insert(slot, select(fact.id(), parser)?, &record.provenance)?;
            }
            if !published { continue; }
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
    #[cfg(feature = "m1")]
    if let Some(output) = retention {
        // Fuel is an evidence read over the installed panel. Require exact
        // pins and every independent row, even for a smaller panel. Only
        // agrees() can additionally report the full KA-RB-04 counts.
        if !comparison.same_inputs || !comparison.missing.is_empty()
            || !comparison.unexpected.is_empty() || !comparison.changed.is_empty()
            || !comparison.outside_period.is_empty() { return None; }
        output.project(&snapshot, &measured, &sender, context)?;
    }
    Some((measured, comparison))
}

fn names(taxonomy: &Page520Taxonomy) -> [&fpline_claim::FilingQName; 4] {
    let concepts = &taxonomy.concepts;
    [&concepts.receipts_16, &concepts.deliveries_30, &concepts.lauf_32, &concepts.filed_total_34]
}
