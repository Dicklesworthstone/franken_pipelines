//! Caller-layer Form 2 gym export over a real, locally pinned taxonomy.
//!
//! A successful export means that package/type/context/unit bindings and the
//! complete emitted fact census survived the actual XBRL decoder. It is not an
//! XML Schema or FERC validation result, Gate qualification, or filing evidence.

use std::collections::BTreeMap;
use std::fmt;

use fpline_stamp::{Audience, ConceptMap, ConceptQName, Draft, Form2XbrlInstance, GYM_XBRL_MARKER,
    StampError, StationDimension, StationIdentity, StationMember, serialize_form2_gym_xbrl};
use fpline_xbrl::{TaxonomySet, TaxonomyError, XbrlError, decode_xbrl};
use fpline_xbrl::taxonomy::{DependencyKind, LoadedTaxonomy, PeriodType};
use fpline_xbrl::xml::ExpandedName;
use fpline_xbrl::xbrl::{ContextMember, NumericToken, PeriodDateKind, UnitMeasures, XbrlContext, XbrlPeriod, XbrlValue};

const INSTANCE: &str = "http://www.xbrl.org/2003/instance";
const SCHEMA: &str = "http://www.w3.org/2001/XMLSchema";
const DIMENSIONS: &str = "http://xbrl.org/2005/xbrldt";

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StampXbrlError {
    Draft(StampError),
    Taxonomy(TaxonomyError),
    Decode(XbrlError),
    Binding(&'static str),
}
impl fmt::Display for StampXbrlError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Draft(error) => fmt::Display::fmt(error, out), Self::Taxonomy(error) => fmt::Display::fmt(error, out),
            Self::Decode(error) => fmt::Display::fmt(error, out), Self::Binding(detail) => write!(out, "Form 2 XBRL binding: {detail}"),
        }
    }
}
impl std::error::Error for StampXbrlError {}

/// The immutable instance returned only after package verification and the real
/// decoder round trip. No boolean pass flag substitutes for those operations.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CheckedForm2Xbrl { instance: Form2XbrlInstance }
impl CheckedForm2Xbrl {
    pub fn instance(&self) -> &Form2XbrlInstance { &self.instance }
}

pub fn export_form2_gym_xbrl(
    draft: &Draft, map: &ConceptMap, taxonomy: &TaxonomySet<'_>, audience: Audience,
) -> Result<CheckedForm2Xbrl, StampXbrlError> {
    // The pure serializer also enforces Gym, internal audience, original draft
    // digest, watermarks, explicit gaps and source/value commitments.
    let instance = serialize_form2_gym_xbrl(draft, map, audience).map_err(StampXbrlError::Draft)?;
    let package = taxonomy.resolve(map.entrypoint()).map_err(StampXbrlError::Taxonomy)?;
    if package.package_id != map.package_id() || package.version != map.taxonomy_version()
        || Some(package.package_sha256) != map.package_sha256()
        || Some(package.entrypoint_sha256) != map.entrypoint_sha256()
    { return Err(binding("shared map does not pin this exact local taxonomy package")); }
    let evidence = draft.form2.as_ref().ok_or_else(|| binding("missing Form 2 evidence"))?;
    for line in &evidence.lines {
        let entry = map.entry_by_id(&line.concept_id).ok_or_else(|| binding("missing shared-map entry"))?;
        let declaration = package.concept(&expanded(&entry.concept)).ok_or_else(|| binding("mapped concept is absent from the pinned taxonomy"))?;
        if declaration.type_name != entry.declared_type.as_ref().map(expanded)
            || declaration.period_type != Some(PeriodType::Duration) || declaration.abstract_
        { return Err(binding("mapped datatype or annual period disagrees with its actual declaration")); }
        let datatype = declaration.type_name.as_ref().ok_or_else(|| binding("mapped datatype is absent"))?;
        let local = builtin_type(datatype).ok_or_else(|| binding("custom datatype needs a separate schema validator"))?;
        if (entry.transform == "duration_hours" && local != "duration")
            || (entry.transform == "decimal" && !numeric_type(local))
        { return Err(binding("mapped transform disagrees with the actual XBRL datatype")); }
        if let Some(station) = &line.station { check_dimensions(station, package)?; }
    }
    let decoded = decode_xbrl(instance.as_bytes(), taxonomy).map_err(StampXbrlError::Decode)?;
    if decoded.document_sha256() != instance.sha256() || decoded.schema_refs.len() != 1
        || decoded.schema_refs[0].entrypoint != map.entrypoint()
        || decoded.facts.len() != instance.facts().len() || decoded.contexts.len() != instance.context_count()
        || decoded.units.len() != instance.unit_count() || !decoded.duplicate_groups.is_empty()
    { return Err(binding("decoded schema, fact, context or unit census differs from the exported draft")); }
    let lines: BTreeMap<_, _> = evidence.lines.iter().map(|line| (line.line_key.as_str(), line)).collect();
    let actual: BTreeMap<_, _> = decoded.facts.iter().map(|fact| (fact.id.as_deref(), fact)).collect();
    if actual.len() != decoded.facts.len() { return Err(binding("decoded fact identifiers are not unique")); }
    for exported in instance.facts() {
        let line = lines.get(exported.line_key.as_str()).ok_or_else(|| binding("exported fact has no draft line"))?;
        let entry = map.entry_by_id(&line.concept_id).ok_or_else(|| binding("exported fact has no mapping"))?;
        let fact = actual.get(&Some(exported.fact_id.as_str())).ok_or_else(|| binding("exported fact is missing after decoding"))?;
        if fact.concept != expanded(&entry.concept) || fact.text != line.rendered_value || fact.nil
            || fact.precision.is_some() || fact.parent_tuple.is_some()
            || fact.declared_type != entry.declared_type.as_ref().map(expanded)
        { return Err(binding("decoded fact value or declaration differs from the draft")); }
        let context = fact.context_index.and_then(|index| decoded.contexts.get(index))
            .ok_or_else(|| binding("decoded fact has no context"))?;
        check_context(context, line.station.as_ref(), draft)?;
        match entry.transform.as_str() {
            "decimal" => {
                if !matches!(fact.value, XbrlValue::Numeric(NumericToken::Finite { .. }))
                    || fact.decimals.as_deref() != Some(entry.scale.to_string().as_str())
                { return Err(binding("quantity did not decode as a finite number with its declared accuracy")); }
                let unit = fact.unit_index.and_then(|index| decoded.units.get(index))
                    .ok_or_else(|| binding("numeric fact lost its unitRef"))?;
                let numerator = entry.unit_measures.iter().map(expanded).collect();
                let expected = if entry.unit_denominator.is_empty() { UnitMeasures::Product(numerator) }
                    else { UnitMeasures::Divide { numerator, denominator: entry.unit_denominator.iter().map(expanded).collect() } };
                if unit.measures != expected { return Err(binding("decoded numeric source measures differ from the shared map")); }
            }
            "duration_hours" => {
                if !matches!(fact.value, XbrlValue::Text) || fact.unit_ref.is_some() || fact.decimals.is_some()
                    || Some(fpline_stamp::parse_operating_duration(&fact.text).map_err(StampXbrlError::Draft)?) != line.exact_value
                { return Err(binding("duration acquired numeric unit/accuracy semantics or changed its exact hours")); }
            }
            _ => return Err(binding("unsupported exported transform")),
        }
    }
    let link = decoded.footnote_links.first().ok_or_else(|| binding("draft disclosure footnotes are absent"))?;
    if decoded.footnote_links.len() != 1 || link.footnotes.len() != instance.facts().len() + 1
        || link.relationships.len() != instance.facts().len() * 2
        || !link.footnotes.iter().any(|note| note.label == "draft_notice" && note.text.contains(GYM_XBRL_MARKER)
            && note.text.contains(&draft.watermark) && note.text.contains(&draft.draft_digest.to_hex()))
    { return Err(binding("draft markers or per-fact provenance did not survive decoding")); }
    Ok(CheckedForm2Xbrl { instance })
}

fn check_dimensions(station: &StationIdentity, package: &LoadedTaxonomy<'_>) -> Result<(), StampXbrlError> {
    for dimension in station.dimensions() {
        let axis = package.concept(&expanded(&dimension.axis)).ok_or_else(|| binding("station axis is absent from the pinned taxonomy"))?;
        if axis.substitution_group.as_ref().is_none_or(|name| name.namespace != DIMENSIONS || name.local != "dimensionItem") {
            return Err(binding("station axis is not a declared XBRL dimension"));
        }
        match &dimension.member {
            StationMember::Explicit(member) => {
                if axis.typed_domain_ref.is_some() || package.concept(&expanded(member)).is_none() {
                    return Err(binding("explicit station member disagrees with the pinned dimension declaration"));
                }
            }
            StationMember::Typed { domain, .. } => {
                let domain = package.concept(&expanded(domain)).ok_or_else(|| binding("station typed domain is absent from the pinned taxonomy"))?;
                if axis.typed_domain_ref.is_none() || domain.id.is_none()
                    || !package.dependencies.iter().any(|edge| edge.kind == DependencyKind::TypedDomainRef
                        && edge.source_uri == axis.source_uri && edge.element_path == axis.element_path
                        && edge.target_uri == domain.source_uri && edge.fragment == domain.id)
                { return Err(binding("station typedMember domain differs from the actual typedDomainRef")); }
            }
        }
    }
    Ok(())
}

fn check_context(context: &XbrlContext<'_>, station: Option<&StationIdentity>, draft: &Draft) -> Result<(), StampXbrlError> {
    if context.entity.identifier != draft.respondent_cid || context.entity.scheme != "urn:franken-pipelines:gym:ferc-cid" {
        return Err(binding("decoded context changed the gym entity identity"));
    }
    let XbrlPeriod::Duration { start, end } = &context.period else { return Err(binding("decoded context is not an annual duration")); };
    if start.kind != PeriodDateKind::DateTime || end.kind != PeriodDateKind::DateTime
        || datetime_seconds(&start.lexical) != Some(draft.period_start_unix)
        || datetime_seconds(&end.lexical) != Some(draft.period_end_unix)
    { return Err(binding("decoded context changed the exact reporting boundaries")); }
    let mut dimensions = Vec::new();
    for (container, name) in [(&context.segment, "segment"), (&context.scenario, "scenario")] {
        if let Some(container) = container {
            for member in &container.members {
                let (axis, member) = match member {
                    ContextMember::Explicit { dimension, member, .. } => (dimension, StationMember::Explicit(qname(member))),
                    ContextMember::Typed { dimension, domain, fragment, .. } => (dimension, StationMember::Typed { domain: qname(domain), text: fragment.text.clone() }),
                    ContextMember::Other(_) => return Err(binding("unexpected non-dimensional context content")),
                };
                dimensions.push(StationDimension { container: name.into(), axis: qname(axis), member });
            }
        }
    }
    let decoded = if dimensions.is_empty() { None }
        else { Some(StationIdentity::new(dimensions).map_err(StampXbrlError::Draft)?) };
    if decoded.as_ref() != station { return Err(binding("decoded station lost its complete typed context")); }
    Ok(())
}

/// Narrow decoder for the explicit dateTime profile emitted by Stamp. This
/// checks the decoded timestamps against the original seconds, independently
/// of the serializer's year/offset formatting.
fn datetime_seconds(value: &str) -> Option<i64> {
    if !value.is_ascii() || !matches!(value.len(), 20 | 25) || value.as_bytes()[10] != b'T'
        || value.as_bytes()[13] != b':' || value.as_bytes()[16] != b':' { return None; }
    let date = value[..10].parse::<fpline_time::CivilDate>().ok()?;
    let instant = fpline_time::Instant::from_utc(date, value[11..13].parse().ok()?, value[14..16].parse().ok()?, value[17..19].parse().ok()?).ok()?;
    let offset = if value.len() == 20 {
        if &value[19..] != "Z" { return None; } 0
    } else {
        if value.as_bytes()[22] != b':' { return None; }
        let hour = value[20..22].parse::<i64>().ok()?;
        let minute = value[23..25].parse::<i64>().ok()?;
        if hour > 14 || minute > 59 || (hour == 14 && minute != 0) { return None; }
        let magnitude = hour * 3600 + minute * 60;
        match value.as_bytes()[19] { b'+' => magnitude, b'-' => -magnitude, _ => return None }
    };
    instant.checked_add_seconds(-offset).ok().map(|at| at.unix_seconds())
}

fn builtin_type(name: &ExpandedName) -> Option<&str> {
    if name.namespace == SCHEMA { Some(&name.local) }
    else if name.namespace == INSTANCE { name.local.strip_suffix("ItemType") } else { None }
}
fn numeric_type(local: &str) -> bool {
    matches!(local, "decimal" | "integer" | "nonPositiveInteger" | "negativeInteger" | "long" | "int" | "short" | "byte"
        | "nonNegativeInteger" | "unsignedLong" | "unsignedInt" | "unsignedShort" | "unsignedByte" | "positiveInteger"
        | "monetary" | "shares" | "pure")
}
fn expanded(name: &ConceptQName) -> ExpandedName { ExpandedName { namespace: name.namespace.clone(), local: name.local_name.clone() } }
fn qname(name: &ExpandedName) -> ConceptQName { ConceptQName { namespace: name.namespace.clone(), local_name: name.local.clone() } }
fn binding(detail: &'static str) -> StampXbrlError { StampXbrlError::Binding(detail) }
