//! A missing admission never proves absence. Check complete source coverage of
//! all requested concepts against the original instance before projecting any row.
use std::collections::{BTreeMap, BTreeSet};
use fpline_claim::{FilingDimensionValue, FilingExtraction, FilingForm, FilingLocator, FilingPeriod, FilingQName, FilingRespondent, ScopeId, SourceSha256};
use fpline_core::hash::{hash, sha256_bytes};
use fpline_filing::admission::{PeriodConvention, filing_period};
use fpline_xbrl::xbrl::{ContextMember, XbrlContext, XbrlPeriod, retained_instance_contexts, retained_schema_ref};
use fpline_envelope::JsonValue;
use fpline_xbrl::xml::{XmlLimits, parse_xml};
use crate::{ServiceNode, filing_store::ConsumerFiling};

fn number(value: Option<&JsonValue>) -> Option<usize> {
    let JsonValue::Number(token) = value? else { return None; };
    token.parse().ok()
}

pub(super) struct Scope<'a> {
    #[cfg(feature = "m1")]
    pub synthetic_replay: bool,
    pub concepts: Vec<(&'a str, &'a FilingQName)>,
    pub axis: &'a FilingQName,
    pub aliases: &'a BTreeMap<FilingDimensionValue, FilingDimensionValue>,
    pub convention: PeriodConvention,
    pub schema_ref: Option<&'a str>,
}

/// Return the canonical annual period and exact raw member when an original
/// context could name one of the selected systems. Unknown aliases in the
/// selected period require an interpretation; they cannot prove absence.
fn relevant(context: &XbrlContext<'_>, scope: &Scope<'_>,
    domains: &BTreeMap<FilingPeriod, BTreeSet<FilingDimensionValue>>,
) -> Option<Option<(FilingPeriod, FilingDimensionValue)>> {
    if matches!(context.period, XbrlPeriod::Forever) { return Some(None); }
    let period = filing_period(&context.period, scope.convention).ok()?;
    let Some(systems) = domains.get(&period) else { return Some(None); };
    let mut members = [&context.segment, &context.scenario].into_iter().flatten()
        .flat_map(|container| container.members.iter());
    let Some(member) = members.next() else { return Some(None); };
    if members.next().is_some() { return Some(None); }
    let (dimension, raw) = match member {
        ContextMember::Explicit { dimension, member, .. } => (dimension, FilingDimensionValue::Explicit(
            FilingQName { namespace: member.namespace.clone(), local_name: member.local.clone() })),
        ContextMember::Typed { dimension, fragment, .. } =>
            (dimension, FilingDimensionValue::Typed(fragment.raw_xml.to_owned())),
        ContextMember::Other(_) => return None,
    };
    if dimension.namespace != scope.axis.namespace || dimension.local != scope.axis.local_name { return Some(None); }
    let canonical = scope.aliases.get(&raw)?;
    Some(systems.contains(canonical).then_some((period, raw)))
}

pub(super) const LINES: [&str; 4] = ["16", "30", "32", "34"];

fn scoped_member<'a>(
    scope: &Scope<'_>, domains: &BTreeMap<FilingPeriod, BTreeSet<FilingDimensionValue>>,
    period: FilingPeriod, dimensions: &'a BTreeMap<FilingQName, FilingDimensionValue>,
) -> Option<&'a FilingDimensionValue> {
    let member = dimensions.get(scope.axis).filter(|_| dimensions.len() == 1)?;
    let system = scope.aliases.get(member)?;
    domains.get(&period)?.contains(system).then_some(member)
}

/// The independently retained printed address also identifies each operand.
/// An erroneous QName entry must not turn an admitted line into an absence.
fn mapped_line(scope: &Scope<'_>, element: &FilingQName, address: Option<&JsonValue>,
    in_scope: bool) -> Option<Option<usize>> {
    let mapped = scope.concepts.iter().position(|(_, name)| *name == element);
    if in_scope && let Some(address) = address
        && address.get("page").and_then(JsonValue::as_str) == Some("520")
        && let Some(line) = address.get("line").and_then(JsonValue::as_str)
        && let Some(physical) = scope.concepts.iter().position(|(value, _)| *value == line)
        && (mapped != Some(physical) || address.get("form").and_then(JsonValue::as_str) != Some("2")) {
        return None;
    }
    Some(mapped)
}

/// Compare membership in both directions. An unrelated occurrence may be
/// skipped only when the admitted cell itself falls outside the frozen scope.
fn matched_coordinate(
    scope: &Scope<'_>, domains: &BTreeMap<FilingPeriod, BTreeSet<FilingDimensionValue>>,
    line: usize, period: FilingPeriod, dimensions: &BTreeMap<FilingQName, FilingDimensionValue>,
    occurrence: Option<&(usize, FilingPeriod, FilingDimensionValue)>,
) -> Option<bool> {
    let member = scoped_member(scope, domains, period, dimensions);
    match occurrence {
        None if member.is_none() => Some(false),
        Some((raw_line, raw_period, raw_member)) if line == *raw_line
            && period == *raw_period && member == Some(raw_member) => Some(true),
        _ => None,
    }
}

/// The current typed and raw-source guards for the complete filing scope must
/// pass before this call. Only native XBRL instance bytes with independent
/// SHA-256 and CAS digest verification can witness a source-wide enumeration.
#[allow(clippy::too_many_arguments)]
pub(super) fn prove(node: &ServiceNode, source: SourceSha256, cid: &ScopeId, filing: &ScopeId,
    records: &[&ConsumerFiling], scope: &Scope<'_>, extraction: &FilingExtraction,
    domains: &BTreeMap<FilingPeriod, BTreeSet<FilingDimensionValue>>) -> Option<()> {
    let original = &records.first()?.source.raw;
    let (_, bytes) = node.cas.get_verified(original.cas_root).ok()?;
    if original.source_sha256 != source || hash(&bytes) != original.content_digest
        || sha256_bytes(&bytes) != *source.as_bytes() { return None; }
    let xml = parse_xml(&bytes, XmlLimits::default()).ok()?;
    let entrypoint = retained_schema_ref(&xml).ok()?;
    if scope.schema_ref.is_some_and(|expected| expected != entrypoint) { return None; }
    let contexts = retained_instance_contexts(&xml).ok()?;
    // A declaration alone must never unseal public filings. The synthetic
    // namespace must cover the entire source, including unselected contexts.
    #[cfg(feature = "m1")]
    if scope.synthetic_replay && (!scope.axis.namespace.starts_with("urn:synthetic:")
        || scope.concepts.iter().any(|(_, name)| !name.namespace.starts_with("urn:synthetic:"))
        || contexts.values().any(|c| !c.entity.scheme.starts_with("urn:synthetic:"))) {
        return None;
    }
    // A genuine annual system row must have an original, single-axis
    // context for its exact canonical member, even if it has no census facts.
    let mut witnessed = BTreeMap::<_, BTreeSet<_>>::new();
    for context in contexts.values() {
        if let Some((period, member)) = relevant(context, scope, domains).flatten() {
            witnessed.entry(period).or_default().insert(scope.aliases.get(&member)?.clone());
        }
    }
    if &witnessed != domains { return None; }
    let mut required = BTreeMap::new();
    for (index, element) in xml.nodes().iter().enumerate() {
        let Some(line) = scope.concepts.iter().position(|(_, name)|
            name.namespace == element.name.namespace && name.local_name == element.name.local) else { continue; };
        // Unresolved structure or a tuple/embedded document cannot turn a
        // source occurrence into an absent line. Refuse unsupported encodings.
        let id = element.attribute("", "contextRef")?.value.trim();
        if let Some((period, member)) = relevant(contexts.get(id)?, scope, domains)? {
            required.insert(index, (line, period, member));
        }
    }
    // Legacy rosters carry no expected entrypoint. They can establish their
    // asserted release vocabulary only through native facts on the mapped
    // axis. XML namespace declarations alone would accept an unused taxonomy.
    if scope.schema_ref.is_none() && !required.values().any(|(i, _, _)| *i < LINES.len()) { return None; }
    let mut admitted = BTreeSet::new();
    for record in records {
        let fact = &record.fact;
        let cell = &fact.key().cell;
        if fact.extraction() != extraction || fact.filing_id() != filing || cell.form != FilingForm::Form2
            || cell.respondent != FilingRespondent::Cid(cid.clone()) { continue; }
        let FilingLocator::Xbrl { element, context, dimensions } = &cell.locator else { continue; };
        let address = record.provenance.get("address");
        let in_scope = scoped_member(scope, domains, cell.period, dimensions).is_some();
        let Some(line) = mapped_line(scope, element, address, in_scope)? else { continue; };
        let address = address?;
        let point = record.provenance.get("coordinate")?;
        let index = number(point.get("node_index"))?;
        if !matched_coordinate(scope, domains, line, cell.period, dimensions, required.get(&index))? {
            continue;
        }
        if record.source.raw.source_sha256 != source || record.source.raw.cas_root != original.cas_root
            || record.source.raw.content_digest != original.content_digest
            || address.get("form")?.as_str()? != "2" || address.get("page")?.as_str()? != "520"
            || address.get("line")?.as_str()? != scope.concepts[line].0
            || point.get("kind")?.as_str()? != "xbrl" || point.get("context")?.as_str()? != context
            || point.get("document_sha256")?.as_str()? != source.to_hex() { return None; }
        let element = xml.node(index)?;
        let JsonValue::Array(range) = point.get("byte_range")? else { return None; };
        if range.len() != 2 || number(range.first())? != element.range.start || number(range.get(1))? != element.range.end
            || xml.element_path(index)? != point.get("element_path")?.as_str()?
            || element.attribute("", "contextRef")?.value.trim() != context
            || !admitted.insert(index) { return None; }
    }
    (admitted.len() == required.len()).then_some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fpline_time::{Instant, TimeInterval};

    #[test]
    fn retained_printed_operand_cannot_be_hidden_by_a_changed_qname() {
        let name = |local: &str| FilingQName { namespace: "urn:old".into(), local_name: local.into() };
        let [receipts, deliveries, lauf, total, axis] = ["Received", "Delivered", "Lauf", "Total", "System"].map(name);
        let wrong = name("DifferentLauf");
        let aliases = BTreeMap::new();
        let scope = Scope { concepts: LINES.into_iter().zip([&receipts, &deliveries, &lauf, &total]).collect(), axis: &axis, aliases: &aliases,
            #[cfg(feature = "m1")]
            synthetic_replay: false,
            convention: PeriodConvention::RequireTimezone, schema_ref: Some("urn:test:entry") };
        let printed = fpline_envelope::json::parse(br#"{"form":"2","page":"520","line":"32"}"#).unwrap();
        assert_eq!(mapped_line(&scope, &lauf, Some(&printed), true), Some(Some(2)));
        assert_eq!(mapped_line(&scope, &wrong, Some(&printed), true), None);
        assert_eq!(mapped_line(&scope, &deliveries, Some(&printed), true), None);
        assert_eq!(mapped_line(&scope, &wrong, Some(&printed), false), Some(None));
    }

    #[test]
    fn selected_cell_requires_its_own_in_scope_raw_occurrence() {
        let axis = FilingQName { namespace: "urn:test".into(), local_name: "SystemAxis".into() };
        let member = FilingDimensionValue::Typed("Main".into());
        let aliases = BTreeMap::from([(member.clone(), member.clone())]);
        let dimensions = BTreeMap::from([(axis.clone(), member.clone())]);
        let period = |end| FilingPeriod::Duration(TimeInterval::new(
            Instant::from_unix_seconds(1), Instant::from_unix_seconds(end),
        ).unwrap());
        let annual = period(365);
        let quarter = period(90);
        let domains = BTreeMap::from([(annual, BTreeSet::from([member.clone()]))]);
        let scope = Scope { axis: &axis, concepts: LINES.into_iter().zip([&axis; 4]).collect(), aliases: &aliases,
            #[cfg(feature = "m1")]
            synthetic_replay: false,
            convention: PeriodConvention::RequireTimezone, schema_ref: None };
        let original = (2, annual, member);
        let check = |period, raw| matched_coordinate(&scope, &domains, 2, period, &dimensions, raw);
        assert_eq!(check(annual, Some(&original)), Some(true));
        assert_eq!(check(quarter, None), Some(false));
        assert_eq!(check(annual, None), None); // annual filing points at a quarterly source node
        assert_eq!(check(quarter, Some(&original)), None); // annual source relabelled as quarterly
        assert_eq!(matched_coordinate(&scope, &domains, 1, annual, &dimensions, Some(&original)), None);
    }
}
