//! Bounded XBRL 2.1 instance decoding over an already verified local taxonomy.
//!
//! This is a source-preserving decoder, not an XML Schema, dimensional, calculation
//! or filing validator. In particular, custom simple types remain explicitly
//! unvalidated, and duplicate observations never choose a winning value.
//!
//! Structural rules follow XBRL 2.1 (2013-02-20 errata), sections 4.2--4.11;
//! dimension containers follow Dimensions 1.0 (2012-01-25 errata), section 3.1.4.

use crate::sha256::sha256_bytes;
use crate::taxonomy::{ConceptDeclaration, DependencyKind, LoadedTaxonomy, PeriodType, TaxonomyError, TaxonomySet, resolve_uri};
use crate::xml::{ExpandedName, XmlContent, XmlDocument, XmlError, XmlLimits, XmlNode, is_ncname, parse_xml};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::Range;

#[path = "retained_periods.rs"]
mod retained_periods;
pub use retained_periods::{RetainedPeriods, retained_instance_contexts, retained_schema_ref};

pub const XBRL_PARSER_ID: &str = "fpline-xbrl.xbrl";
pub const XBRL_PARSER_VERSION: &str = "2";

const INSTANCE: &str = "http://www.xbrl.org/2003/instance";
const LINKBASE: &str = "http://www.xbrl.org/2003/linkbase";
const XLINK: &str = "http://www.w3.org/1999/xlink";
const XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";
const XML: &str = "http://www.w3.org/XML/1998/namespace";
const XSD: &str = "http://www.w3.org/2001/XMLSchema";
const DIMENSIONS: &str = "http://xbrl.org/2006/xbrldi";
const XHTML: &str = "http://www.w3.org/1999/xhtml";
const FACT_FOOTNOTE: &str = "http://www.xbrl.org/2003/arcrole/fact-footnote";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct XbrlLimits {
    pub xml: XmlLimits,
    pub max_contexts: usize,
    pub max_units: usize,
    pub max_facts: usize,
    pub max_dimensions: usize,
    pub max_footnote_links: usize,
    pub max_footnotes: usize,
    pub max_footnote_arcs: usize,
    pub max_footnote_relationships: usize,
    /// Cumulative budget for semantic string copies, QName expansion and keys.
    pub max_canonical_bytes: usize,
}

impl Default for XbrlLimits {
    fn default() -> Self {
        Self {
            xml: XmlLimits::default(),
            max_contexts: 100_000,
            max_units: 100_000,
            max_facts: 1_000_000,
            max_dimensions: 1_000_000,
            max_footnote_links: 10_000,
            max_footnotes: 100_000,
            max_footnote_arcs: 100_000,
            max_footnote_relationships: 1_000_000,
            max_canonical_bytes: 128 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum XbrlResource {
    Contexts,
    Units,
    Facts,
    Dimensions,
    FootnoteLinks,
    Footnotes,
    FootnoteArcs,
    FootnoteRelationships,
    CanonicalBytes,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum XbrlErrorKind {
    MalformedXml(XmlError),
    MissingSchemaRef,
    UnknownTaxonomy(TaxonomyError),
    InvalidStructure,
    DuplicateId,
    UnknownConcept,
    UnknownContext,
    UnknownUnit,
    InvalidContext,
    UnsupportedContext,
    InvalidUnit,
    InvalidFact,
    UnsupportedFact,
    InvalidFootnote,
    UnsupportedReference,
    ResourceLimit(XbrlResource),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct XbrlError {
    pub kind: XbrlErrorKind,
    pub offset: usize,
    pub detail: &'static str,
}

impl fmt::Display for XbrlError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "XBRL error at byte {}: {}", self.offset, self.detail)
    }
}

impl std::error::Error for XbrlError {}

impl From<XmlError> for XbrlError {
    fn from(error: XmlError) -> Self {
        Self { offset: error.offset, detail: "XML input refused", kind: XbrlErrorKind::MalformedXml(error) }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceLocator {
    pub document_sha256: [u8; 32],
    /// One-based element-child positions, including the document element: /1/2.
    pub element_path: String,
    pub byte_range: Range<usize>,
    pub node_index: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InstanceSchemaRef {
    pub href: String,
    pub resolved_href: String,
    pub package_id: String,
    pub version: String,
    pub entrypoint: String,
    /// Digest of the taxonomy loader's canonical pinned-resource manifest.
    pub package_sha256: [u8; 32],
    pub entrypoint_sha256: [u8; 32],
    pub locator: SourceLocator,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InstanceReference {
    pub kind: ExpandedName,
    pub href: String,
    pub resolved_href: String,
    pub locator: SourceLocator,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EntityIdentifier<'a> {
    pub scheme: String,
    /// XML-decoded source text, before the XML Schema token whitespace facet.
    pub identifier: String,
    pub raw_lexical_token: &'a str,
    pub locator: SourceLocator,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PeriodDateKind {
    Date,
    DateTime,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeriodDate {
    /// Exact XML-decoded date/dateTime text; no timezone or day-boundary rewrite.
    pub lexical: String,
    pub kind: PeriodDateKind,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum XbrlPeriod {
    Instant(PeriodDate),
    Duration { start: PeriodDate, end: PeriodDate },
    Forever,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContextFragment<'a> {
    pub name: ExpandedName,
    pub raw_xml: &'a str,
    pub text: String,
    pub locator: SourceLocator,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ContextMember<'a> {
    Explicit {
        dimension: ExpandedName,
        member: ExpandedName,
        fragment: ContextFragment<'a>,
    },
    Typed {
        dimension: ExpandedName,
        domain: ExpandedName,
        /// Includes every nested text node in document order, without trimming.
        fragment: ContextFragment<'a>,
        domain_node: usize,
    },
    /// XBRL permits non-dimensional content in segment/scenario. It is retained.
    Other(ContextFragment<'a>),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContextContainer<'a> {
    pub members: Vec<ContextMember<'a>>,
    pub raw_xml: &'a str,
    pub locator: SourceLocator,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct XbrlContext<'a> {
    pub id: String,
    pub entity: EntityIdentifier<'a>,
    pub period: XbrlPeriod,
    pub segment: Option<ContextContainer<'a>>,
    pub scenario: Option<ContextContainer<'a>>,
    pub locator: SourceLocator,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UnitMeasures {
    Product(Vec<ExpandedName>),
    Divide { numerator: Vec<ExpandedName>, denominator: Vec<ExpandedName> },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct XbrlUnit {
    pub id: String,
    pub measures: UnitMeasures,
    pub locator: SourceLocator,
}

/// Exact base-ten representation, with no binary floating point or rounding.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NumericToken {
    Finite { negative: bool, coefficient: String, exponent: i64 },
    PositiveInfinity,
    NegativeInfinity,
    NaN,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum XbrlValue {
    Nil,
    /// Present simple numeric item whose decoded text is empty or XML whitespace.
    /// This retains an incomplete source observation, not a numeric value or a
    /// claim that the source satisfies its XML Schema datatype.
    BlankNumeric,
    Numeric(NumericToken),
    Fraction { numerator: NumericToken, denominator: NumericToken },
    Text,
    /// The custom declared type has not been interpreted as an XSD type.
    UnvalidatedSimple,
    Tuple { children: Vec<usize> },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct XbrlFact<'a> {
    pub concept: ExpandedName,
    pub declared_type: Option<ExpandedName>,
    pub id: Option<String>,
    pub context_ref: Option<String>,
    pub context_index: Option<usize>,
    pub unit_ref: Option<String>,
    pub unit_index: Option<usize>,
    pub parent_tuple: Option<usize>,
    pub raw_lexical_token: &'a str,
    /// XML character/entity decoding only; never a guessed number or zero.
    pub text: String,
    pub nil: bool,
    pub nil_lexical: Option<String>,
    pub decimals: Option<String>,
    pub precision: Option<String>,
    pub language: Option<String>,
    pub value: XbrlValue,
    pub locator: SourceLocator,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DuplicateStatus {
    /// Same decoded value and accuracy metadata; every source remains present.
    Identical,
    /// Different nil states or unequal exact (INF) finite numeric observations.
    Conflicting,
    /// Different observations whose datatype/accuracy needs downstream analysis.
    RequiresAnalysis,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DuplicateGroup {
    pub fact_indices: Vec<usize>,
    pub status: DuplicateStatus,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FootnoteArcUse {
    Optional,
    Prohibited,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FootnoteLocator {
    pub label: String,
    pub href: String,
    pub fact_index: usize,
    pub locator: SourceLocator,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Footnote<'a> {
    pub id: Option<String>,
    pub label: String,
    pub role: Option<String>,
    pub language: String,
    pub text: String,
    pub raw_inner_xml: &'a str,
    pub locator: SourceLocator,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FootnoteArc {
    pub from: String,
    pub to: String,
    pub arcrole: String,
    pub order: Option<String>,
    pub priority: Option<String>,
    pub use_: FootnoteArcUse,
    pub locator: SourceLocator,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FootnoteEndpoint {
    Fact(usize),
    /// Index into this footnote link's `footnotes` vector.
    Footnote(usize),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FootnoteRelationship {
    pub from: FootnoteEndpoint,
    pub to: FootnoteEndpoint,
    /// Raw arc index, preserving prohibition and priority; not an effective arc.
    pub arc_index: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FootnoteLink<'a> {
    pub role: Option<String>,
    pub locators: Vec<FootnoteLocator>,
    pub footnotes: Vec<Footnote<'a>>,
    pub arcs: Vec<FootnoteArc>,
    pub relationships: Vec<FootnoteRelationship>,
    pub title_nodes: Vec<usize>,
    pub locator: SourceLocator,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct XbrlDocument<'a> {
    xml: XmlDocument<'a>,
    document_sha256: [u8; 32],
    pub schema_refs: Vec<InstanceSchemaRef>,
    pub references: Vec<InstanceReference>,
    pub contexts: Vec<XbrlContext<'a>>,
    pub units: Vec<XbrlUnit>,
    /// Preorder traversal retains duplicate items and tuple parentage.
    pub facts: Vec<XbrlFact<'a>>,
    pub duplicate_groups: Vec<DuplicateGroup>,
    pub footnote_links: Vec<FootnoteLink<'a>>,
}

impl<'a> XbrlDocument<'a> {
    pub fn source(&self) -> &'a str { self.xml.source() }
    pub fn xml(&self) -> &XmlDocument<'a> { &self.xml }
    /// Digest of the immutable input bytes, fixed when the document is decoded.
    pub fn document_sha256(&self) -> [u8; 32] { self.document_sha256 }
    pub fn resolve_locator(&self, locator: &SourceLocator) -> Option<&'a str> {
        if locator.document_sha256 != self.document_sha256 { return None; }
        let node = self.xml.node(locator.node_index)?;
        if node.range != locator.byte_range
            || self.xml.element_path(locator.node_index)? != locator.element_path
        { return None; }
        self.xml.raw(&locator.byte_range)
    }
}

#[doc = "fpline-fuzz-entry: xbrl_form2"]
pub fn decode_xbrl<'a>(bytes: &'a [u8], taxonomy: &TaxonomySet<'_>) -> Result<XbrlDocument<'a>, XbrlError> {
    decode_xbrl_with_limits(bytes, taxonomy, XbrlLimits::default())
}

pub fn decode_xbrl_with_limits<'a>(
    bytes: &'a [u8], taxonomy: &TaxonomySet<'_>, limits: XbrlLimits,
) -> Result<XbrlDocument<'a>, XbrlError> {
    let xml = parse_xml(bytes, limits.xml)?;
    let root = &xml.nodes()[xml.root()];
    if !is_name(root, INSTANCE, "xbrl") || !element_only(root) {
        return Err(error(root, XbrlErrorKind::InvalidStructure, "expected an XBRL instance document element"));
    }
    let digest = sha256_bytes(bytes);
    let mut remaining_bytes = limits.max_canonical_bytes;
    preflight_semantic_bytes(&xml, &mut remaining_bytes)?;
    let mut bindings = Vec::new();
    let mut bound_entrypoints = BTreeSet::new();
    let mut schema_refs = Vec::new();
    let mut reference_nodes = Vec::new();
    let mut context_nodes = Vec::new();
    let mut unit_nodes = Vec::new();
    let mut fact_nodes = Vec::new();
    let mut footnote_nodes = Vec::new();
    let mut phase = 0;
    for &index in &root.children {
        let node = &xml.nodes()[index];
        if is_name(node, LINKBASE, "schemaRef") {
            if phase != 0 { return Err(error(node, XbrlErrorKind::InvalidStructure, "schemaRef must precede other instance children")); }
            let (href, resolved) = schema_reference(&xml, index, &mut remaining_bytes)?;
            let package = taxonomy.resolve(&resolved).map_err(|cause| error(node, XbrlErrorKind::UnknownTaxonomy(cause), "schemaRef has no matching pinned taxonomy"))?;
            for value in [&package.package_id, &package.version, &package.entrypoint, &resolved] {
                charge_bytes(value.len(), &mut remaining_bytes, node)?;
            }
            schema_refs.push(InstanceSchemaRef {
                href: href.to_owned(), resolved_href: resolved,
                package_id: package.package_id.clone(), version: package.version.clone(),
                entrypoint: package.entrypoint.clone(), package_sha256: package.package_sha256,
                entrypoint_sha256: package.entrypoint_sha256, locator: locator(&xml, index, digest),
            });
            if bound_entrypoints.insert(package.entrypoint.as_str()) { bindings.push(package); }
        } else if is_name(node, LINKBASE, "linkbaseRef") {
            if phase > 1 { return Err(error(node, XbrlErrorKind::InvalidStructure, "linkbaseRef must precede roles, contexts and facts")); }
            phase = 1;
            reference_nodes.push(index);
        } else if is_name(node, LINKBASE, "roleRef") || is_name(node, LINKBASE, "arcroleRef") {
            if phase > 2 { return Err(error(node, XbrlErrorKind::InvalidStructure, "role references must precede contexts and facts")); }
            phase = 2;
            reference_nodes.push(index);
        } else {
            phase = 3;
            if is_name(node, INSTANCE, "context") { context_nodes.push(index); }
            else if is_name(node, INSTANCE, "unit") { unit_nodes.push(index); }
            else if is_name(node, LINKBASE, "footnoteLink") { footnote_nodes.push(index); }
            else if node.name.namespace == INSTANCE || node.name.namespace == LINKBASE || node.name.namespace.is_empty() {
                return Err(error(node, XbrlErrorKind::InvalidStructure, "unsupported child of XBRL instance"));
            } else { fact_nodes.push(index); }
        }
    }
    if bindings.is_empty() { return Err(error(root, XbrlErrorKind::MissingSchemaRef, "instance must declare a pinned schemaRef")); }
    let mut resource_pins = BTreeMap::new();
    for package in &bindings {
        for resource in &package.resources {
            if let Some(previous) = resource_pins.insert(resource.uri.as_str(), resource.sha256)
                && previous != resource.sha256
            {
                return Err(error(root, XbrlErrorKind::UnknownTaxonomy(TaxonomyError::InvalidPackage {
                    resource: None, detail: "schemaRefs bind the same resource URI to different bytes",
                }), "schemaRefs disagree on a pinned taxonomy resource"));
            }
        }
    }
    check_count(context_nodes.len(), limits.max_contexts, XbrlResource::Contexts, root)?;
    check_count(unit_nodes.len(), limits.max_units, XbrlResource::Units, root)?;
    check_count(footnote_nodes.len(), limits.max_footnote_links, XbrlResource::FootnoteLinks, root)?;
    let references = decode_references(&xml, &reference_nodes, &bindings, digest, &mut remaining_bytes)?;
    let mut ids = BTreeSet::new();
    register_id(root, &mut ids)?;
    for &index in &reference_nodes { register_id(&xml.nodes()[index], &mut ids)?; }
    let mut contexts = Vec::new();
    let mut context_ids = BTreeMap::new();
    let mut dimensions = 0;
    for index in context_nodes {
        register_id(&xml.nodes()[index], &mut ids)?;
        let context = decode_context(&xml, index, digest, &mut dimensions, limits)?;
        context_ids.insert(context.id.clone(), contexts.len());
        contexts.push(context);
    }
    let mut units = Vec::new();
    let mut unit_ids = BTreeMap::new();
    for index in unit_nodes {
        register_id(&xml.nodes()[index], &mut ids)?;
        let unit = decode_unit(&xml, index, digest)?;
        unit_ids.insert(unit.id.clone(), units.len());
        units.push(unit);
    }
    let mut facts: Vec<XbrlFact<'a>> = Vec::new();
    let mut fact_ids = BTreeMap::new();
    let mut concept_kinds = BTreeMap::new();
    let mut pending: Vec<(usize, Option<usize>)> = fact_nodes.into_iter().rev().map(|index| (index, None)).collect();
    while let Some((index, parent_tuple)) = pending.pop() {
        let node = &xml.nodes()[index];
        register_id(node, &mut ids)?;
        check_count(facts.len().saturating_add(1), limits.max_facts, XbrlResource::Facts, node)?;
        let fact = decode_fact(&xml, index, parent_tuple, &bindings, &contexts, &context_ids, &unit_ids, digest, &mut remaining_bytes, &mut concept_kinds)?;
        let fact_index = facts.len();
        if let Some(id) = &fact.id { fact_ids.insert(id.clone(), fact_index); }
        if matches!(fact.value, XbrlValue::Tuple { .. }) {
            pending.extend(node.children.iter().rev().map(|&child| (child, Some(fact_index))));
        }
        if let Some(parent) = parent_tuple
            && let XbrlValue::Tuple { children } = &mut facts[parent].value
        { children.push(fact_index); }
        facts.push(fact);
    }
    let mut footnote_links = Vec::new();
    let mut totals = FootnoteTotals::default();
    for index in footnote_nodes {
        footnote_links.push(decode_footnote_link(&xml, index, &fact_ids, digest, limits, &mut totals, &mut ids, &mut remaining_bytes)?);
    }
    let duplicate_groups = group_duplicates(&xml, &contexts, &units, &facts, remaining_bytes)?;
    Ok(XbrlDocument { xml, document_sha256: digest, schema_refs, references, contexts, units, facts, duplicate_groups, footnote_links })
}

fn error(node: &XmlNode, kind: XbrlErrorKind, detail: &'static str) -> XbrlError {
    XbrlError { kind, offset: node.range.start, detail }
}

fn attr<'a>(node: &'a XmlNode, namespace: &str, local: &str) -> Option<&'a str> {
    node.attribute(namespace, local).map(|attribute| attribute.value.as_str())
}

fn required<'a>(node: &'a XmlNode, namespace: &str, local: &str, kind: XbrlErrorKind) -> Result<&'a str, XbrlError> {
    attr(node, namespace, local).filter(|text| !trim_xml(text).is_empty()).ok_or_else(|| error(node, kind, "required attribute is missing or empty"))
}

fn is_name(node: &XmlNode, namespace: &str, local: &str) -> bool {
    node.name.namespace == namespace && node.name.local == local
}

fn trim_xml(text: &str) -> &str { text.trim_matches([' ', '\t', '\r', '\n']) }

fn collapse_xml(text: &str) -> String {
    text.split([' ', '\t', '\r', '\n']).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
}

fn element_only(node: &XmlNode) -> bool {
    node.content.iter().all(|part| match part { XmlContent::Text { value, .. } => trim_xml(value).is_empty(), _ => true })
}

fn require_empty(node: &XmlNode, kind: XbrlErrorKind) -> Result<(), XbrlError> {
    if !node.children.is_empty() || !element_only(node) { return Err(error(node, kind, "element must have empty content")); }
    Ok(())
}

fn require_xlink(node: &XmlNode, value: &str) -> Result<(), XbrlError> {
    if attr(node, XLINK, "type").map(trim_xml) != Some(value) {
        return Err(error(node, XbrlErrorKind::InvalidStructure, "missing or incorrect xlink:type"));
    }
    Ok(())
}

fn locator(xml: &XmlDocument<'_>, index: usize, digest: [u8; 32]) -> SourceLocator {
    SourceLocator { document_sha256: digest, element_path: xml.element_path(index).unwrap_or_default(), byte_range: xml.nodes()[index].range.clone(), node_index: index }
}

fn raw_inner<'a>(xml: &XmlDocument<'a>, node: &XmlNode) -> &'a str {
    // Ranges are created only by the XML parser and always end on UTF-8 boundaries.
    &xml.source()[node.inner_range.clone()]
}

fn check_count(count: usize, limit: usize, resource: XbrlResource, node: &XmlNode) -> Result<(), XbrlError> {
    if count > limit { return Err(error(node, XbrlErrorKind::ResourceLimit(resource), "XBRL resource limit exceeded")); }
    Ok(())
}

fn charge_bytes(count: usize, remaining: &mut usize, node: &XmlNode) -> Result<(), XbrlError> {
    if count > *remaining {
        return Err(error(node, XbrlErrorKind::ResourceLimit(XbrlResource::CanonicalBytes), "semantic string budget exceeded"));
    }
    *remaining -= count;
    Ok(())
}

fn preflight_semantic_bytes(xml: &XmlDocument<'_>, remaining: &mut usize) -> Result<(), XbrlError> {
    // Reserve all ordinary string copies before constructing semantic records.
    // A text node occurs in at most one fact, dimension fragment or footnote;
    // tuples deliberately never concatenate their descendant fact values.
    let mut path_lengths = vec![0_usize; xml.nodes().len()];
    path_lengths[xml.root()] = 2;
    for (index, node) in xml.nodes().iter().enumerate() {
        charge_bytes(path_lengths[index], remaining, node)?;
        for (ordinal, &child) in node.children.iter().enumerate() {
            let mut digits = 1;
            let mut value = ordinal + 1;
            while value >= 10 { digits += 1; value /= 10; }
            path_lengths[child] = path_lengths[index].saturating_add(digits + 1);
        }
        let mut count = node.name.namespace.len().saturating_add(node.name.local.len());
        for attribute in &node.attributes {
            count = count.saturating_add(attribute.value.len());
        }
        for part in &node.content {
            if let XmlContent::Text { value, .. } = part { count = count.saturating_add(value.len()); }
        }
        charge_bytes(count.saturating_mul(4), remaining, node)?;
    }
    for (index, node) in xml.nodes().iter().enumerate() {
        if let Some(value) = attr(node, "", "dimension")
            && node.name.namespace == DIMENSIONS
        { charge_qname(node, trim_xml(value), remaining)?; }
        if let Some(value) = attr(node, XSI, "type") { charge_qname(node, trim_xml(value), remaining)?; }
        if is_name(node, INSTANCE, "measure") || is_name(node, DIMENSIONS, "explicitMember") {
            charge_qname(node, trim_xml(&xml.text_content(index)?), remaining)?;
        }
    }
    Ok(())
}

fn charge_qname(node: &XmlNode, token: &str, remaining: &mut usize) -> Result<(), XbrlError> {
    let (prefix, local) = token.split_once(':').unwrap_or(("", token));
    let namespace_length = node.namespaces.get(prefix).map_or(0, String::len);
    charge_bytes(namespace_length.saturating_add(local.len()).saturating_mul(4), remaining, node)
}

fn register_id(node: &XmlNode, ids: &mut BTreeSet<String>) -> Result<(), XbrlError> {
    if let Some(id) = attr(node, "", "id") {
        let id = trim_xml(id);
        if !is_ncname(id) || !ids.insert(id.to_owned()) {
            return Err(error(node, XbrlErrorKind::DuplicateId, "invalid or duplicate XBRL ID"));
        }
    }
    Ok(())
}

fn context_attributes(node: &XmlNode, allowed: &[&str]) -> Result<(), XbrlError> {
    if node.attributes.iter().any(|attribute| !attribute.name.namespace.is_empty() || !allowed.contains(&attribute.name.local.as_str())) {
        return Err(error(node, XbrlErrorKind::UnsupportedContext, "unsupported attributes in context structure"));
    }
    Ok(())
}

fn effective_attribute<'a>(xml: &'a XmlDocument<'_>, mut index: usize, namespace: &str, local: &str) -> Option<&'a str> {
    loop {
        let node = &xml.nodes()[index];
        if let Some(value) = attr(node, namespace, local) { return Some(value); }
        index = node.parent?;
    }
}

fn effective_base(xml: &XmlDocument<'_>, mut index: usize, remaining: &mut usize) -> Result<Option<String>, XbrlError> {
    let mut chain = Vec::new();
    loop {
        let node = &xml.nodes()[index];
        if let Some(value) = attr(node, XML, "base") { chain.push((node, value)); }
        if let Some(parent) = node.parent { index = parent; } else { break; }
    }
    let mut base: Option<String> = None;
    for (node, value) in chain.into_iter().rev() {
        charge_bytes(base.as_ref().map_or(0, String::len).saturating_add(value.len()).saturating_add(4), remaining, node)?;
        base = Some(resolve_uri(base.as_deref().unwrap_or(""), trim_xml(value))
            .map_err(|_| error(node, XbrlErrorKind::UnsupportedReference, "invalid xml:base URI reference"))?);
    }
    Ok(base)
}

fn schema_reference<'a>(xml: &'a XmlDocument<'_>, index: usize, remaining: &mut usize)
    -> Result<(&'a str, String), XbrlError> {
    let node = &xml.nodes()[index];
    require_xlink(node, "simple")?;
    require_empty(node, XbrlErrorKind::InvalidStructure)?;
    let href = required(node, XLINK, "href", XbrlErrorKind::InvalidStructure)?;
    Ok((href, resolved_reference(xml, index, href, remaining)?))
}

fn resolved_reference(xml: &XmlDocument<'_>, index: usize, reference: &str, remaining: &mut usize) -> Result<String, XbrlError> {
    if let Some(base) = effective_base(xml, index, remaining)? {
        charge_bytes(base.len().saturating_add(reference.len()).saturating_add(4), remaining, &xml.nodes()[index])?;
        resolve_uri(&base, trim_xml(reference)).map_err(|_| error(&xml.nodes()[index], XbrlErrorKind::UnsupportedReference, "cannot resolve URI reference against xml:base"))
    } else {
        charge_bytes(reference.len(), remaining, &xml.nodes()[index])?;
        Ok(trim_xml(reference).to_owned())
    }
}

fn decode_references(
    xml: &XmlDocument<'_>, nodes: &[usize], bindings: &[&LoadedTaxonomy<'_>], digest: [u8; 32], remaining: &mut usize,
) -> Result<Vec<InstanceReference>, XbrlError> {
    let mut references = Vec::new();
    for &index in nodes {
        let node = &xml.nodes()[index];
        require_xlink(node, "simple")?;
        require_empty(node, XbrlErrorKind::InvalidStructure)?;
        let href = required(node, XLINK, "href", XbrlErrorKind::InvalidStructure)?;
        let resolved_href = resolved_reference(xml, index, href, remaining)?;
        let resource = resolved_href.split('#').next().unwrap_or("");
        let package = bindings.iter().find(|package| package.contains_resource(resource))
            .ok_or_else(|| error(node, XbrlErrorKind::UnsupportedReference, "instance reference is outside the pinned taxonomy graph"))?;
        if is_name(node, LINKBASE, "linkbaseRef") && attr(node, XLINK, "arcrole") != Some("http://www.w3.org/1999/xlink/properties/linkbase") {
            return Err(error(node, XbrlErrorKind::InvalidStructure, "linkbaseRef requires the standard linkbase arcrole"));
        }
        let (kind, role_uri) = if is_name(node, LINKBASE, "roleRef") {
            (DependencyKind::RoleRef, Some(required(node, "", "roleURI", XbrlErrorKind::InvalidStructure)?))
        } else if is_name(node, LINKBASE, "arcroleRef") {
            (DependencyKind::ArcroleRef, Some(required(node, "", "arcroleURI", XbrlErrorKind::InvalidStructure)?))
        } else { (DependencyKind::LinkbaseRef, None) };
        package.validate_reference(&resolved_href, kind, role_uri)
            .map_err(|_| error(node, XbrlErrorKind::UnsupportedReference, "reference target, fragment or role URI disagrees with the pinned taxonomy"))?;
        references.push(InstanceReference { kind: node.name.clone(), href: href.to_owned(), resolved_href, locator: locator(xml, index, digest) });
    }
    Ok(references)
}

fn decode_context<'a>(
    xml: &XmlDocument<'a>, index: usize, digest: [u8; 32], dimensions: &mut usize, limits: XbrlLimits,
) -> Result<XbrlContext<'a>, XbrlError> {
    let node = &xml.nodes()[index];
    let id = required(node, "", "id", XbrlErrorKind::InvalidContext)?;
    context_attributes(node, &["id"])?;
    if !element_only(node) || !(2..=3).contains(&node.children.len()) {
        return Err(error(node, XbrlErrorKind::UnsupportedContext, "context requires entity, period and optional scenario"));
    }
    let entity_node = &xml.nodes()[node.children[0]];
    let period_node = &xml.nodes()[node.children[1]];
    context_attributes(entity_node, &[])?;
    context_attributes(period_node, &[])?;
    if !is_name(entity_node, INSTANCE, "entity") || !is_name(period_node, INSTANCE, "period")
        || !element_only(entity_node) || !(1..=2).contains(&entity_node.children.len())
    { return Err(error(node, XbrlErrorKind::UnsupportedContext, "unsupported context structure")); }
    let identifier_index = entity_node.children[0];
    let identifier = &xml.nodes()[identifier_index];
    context_attributes(identifier, &["scheme"])?;
    if !is_name(identifier, INSTANCE, "identifier") || !identifier.children.is_empty() {
        return Err(error(identifier, XbrlErrorKind::UnsupportedContext, "entity must begin with a simple identifier"));
    }
    let scheme = required(identifier, "", "scheme", XbrlErrorKind::InvalidContext)?.to_owned();
    let entity = EntityIdentifier { scheme, identifier: xml.text_content(identifier_index)?, raw_lexical_token: raw_inner(xml, identifier), locator: locator(xml, identifier_index, digest) };
    let mut seen_dimensions = BTreeSet::new();
    let segment = if let Some(&part) = entity_node.children.get(1) {
        if !is_name(&xml.nodes()[part], INSTANCE, "segment") {
            return Err(error(&xml.nodes()[part], XbrlErrorKind::UnsupportedContext, "unsupported entity child"));
        }
        Some(decode_container(xml, part, digest, dimensions, &mut seen_dimensions, limits)?)
    } else { None };
    let period = decode_period(xml, node.children[1])?;
    let scenario = if let Some(&part) = node.children.get(2) {
        if !is_name(&xml.nodes()[part], INSTANCE, "scenario") {
            return Err(error(&xml.nodes()[part], XbrlErrorKind::UnsupportedContext, "unsupported context child"));
        }
        Some(decode_container(xml, part, digest, dimensions, &mut seen_dimensions, limits)?)
    } else { None };
    Ok(XbrlContext { id: trim_xml(id).to_owned(), entity, period, segment, scenario, locator: locator(xml, index, digest) })
}

fn decode_container<'a>(
    xml: &XmlDocument<'a>, index: usize, digest: [u8; 32], dimensions: &mut usize,
    seen: &mut BTreeSet<ExpandedName>, limits: XbrlLimits,
) -> Result<ContextContainer<'a>, XbrlError> {
    let node = &xml.nodes()[index];
    context_attributes(node, &[])?;
    if !element_only(node) || node.children.is_empty() {
        return Err(error(node, XbrlErrorKind::UnsupportedContext, "segment/scenario must contain extension elements"));
    }
    let mut members = Vec::new();
    for &child in &node.children {
        let child_node = &xml.nodes()[child];
        let fragment = ContextFragment { name: child_node.name.clone(), raw_xml: &xml.source()[child_node.range.clone()], text: xml.text_content(child)?, locator: locator(xml, child, digest) };
        if child_node.name.namespace == DIMENSIONS {
            context_attributes(child_node, &["dimension"])?;
            *dimensions = dimensions.saturating_add(1);
            check_count(*dimensions, limits.max_dimensions, XbrlResource::Dimensions, child_node)?;
            let dimension = child_node.resolve_qname(trim_xml(required(child_node, "", "dimension", XbrlErrorKind::InvalidContext)?))?;
            if !seen.insert(dimension.clone()) {
                return Err(error(child_node, XbrlErrorKind::InvalidContext, "context repeats a dimension"));
            }
            if is_name(child_node, DIMENSIONS, "explicitMember") {
                if !child_node.children.is_empty() { return Err(error(child_node, XbrlErrorKind::InvalidContext, "explicitMember must contain a QName")); }
                let member = child_node.resolve_qname(trim_xml(&fragment.text))?;
                members.push(ContextMember::Explicit { dimension, member, fragment });
            } else if is_name(child_node, DIMENSIONS, "typedMember") {
                if child_node.children.len() != 1 || !element_only(child_node) {
                    return Err(error(child_node, XbrlErrorKind::UnsupportedContext, "typedMember requires exactly one domain element"));
                }
                let domain_node = child_node.children[0];
                let domain = xml.nodes()[domain_node].name.clone();
                if domain.namespace == DIMENSIONS || domain.namespace.is_empty() {
                    return Err(error(child_node, XbrlErrorKind::UnsupportedContext, "typedMember domain must use a taxonomy namespace"));
                }
                members.push(ContextMember::Typed { dimension, domain, fragment, domain_node });
            } else { return Err(error(child_node, XbrlErrorKind::UnsupportedContext, "unknown dimensional context element")); }
        } else if child_node.name.namespace == INSTANCE || child_node.name.namespace.is_empty() {
            return Err(error(child_node, XbrlErrorKind::UnsupportedContext, "segment/scenario extension must not use the instance namespace"));
        } else { members.push(ContextMember::Other(fragment)); }
    }
    Ok(ContextContainer { members, raw_xml: &xml.source()[node.range.clone()], locator: locator(xml, index, digest) })
}

fn decode_period(xml: &XmlDocument<'_>, index: usize) -> Result<XbrlPeriod, XbrlError> {
    let node = &xml.nodes()[index];
    if !element_only(node) { return Err(error(node, XbrlErrorKind::UnsupportedContext, "period has unexpected text")); }
    match node.children.as_slice() {
        [only] if is_name(&xml.nodes()[*only], INSTANCE, "forever") => {
            context_attributes(&xml.nodes()[*only], &[])?;
            require_empty(&xml.nodes()[*only], XbrlErrorKind::InvalidContext)?;
            Ok(XbrlPeriod::Forever)
        }
        [only] if is_name(&xml.nodes()[*only], INSTANCE, "instant") => Ok(XbrlPeriod::Instant(decode_date(xml, *only)?.0)),
        [start, end] if is_name(&xml.nodes()[*start], INSTANCE, "startDate") && is_name(&xml.nodes()[*end], INSTANCE, "endDate") => {
            let (start_date, start_point) = decode_date(xml, *start)?;
            let (end_date, mut end_point) = decode_date(xml, *end)?;
            if end_date.kind == PeriodDateKind::Date { end_point.seconds += 86_400; }
            if !definitely_after(&end_point, &start_point) {
                return Err(error(node, XbrlErrorKind::UnsupportedContext, "duration end is not provably after start"));
            }
            Ok(XbrlPeriod::Duration { start: start_date, end: end_date })
        }
        _ => Err(error(node, XbrlErrorKind::UnsupportedContext, "unsupported period shape")),
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
struct DatePoint { seconds: i64, fraction: String, timezone_known: bool }

fn decode_date(xml: &XmlDocument<'_>, index: usize) -> Result<(PeriodDate, DatePoint), XbrlError> {
    let node = &xml.nodes()[index];
    context_attributes(node, &[])?;
    if !node.children.is_empty() { return Err(error(node, XbrlErrorKind::InvalidContext, "date must have simple content")); }
    let lexical = xml.text_content(index)?;
    let (kind, point) = parse_date(trim_xml(&lexical)).ok_or_else(|| error(node, XbrlErrorKind::UnsupportedContext, "unsupported or invalid XML Schema date/dateTime"))?;
    Ok((PeriodDate { lexical, kind }, point))
}

// Positive Gregorian years fitting i32 are supported. Other date domains are
// refused as UnsupportedContext instead of assigning a guessed period.
fn parse_date(text: &str) -> Option<(PeriodDateKind, DatePoint)> {
    let bytes = text.as_bytes();
    let year_end = bytes.iter().position(|&byte| byte == b'-')?;
    if year_end < 4 || !bytes[..year_end].iter().all(u8::is_ascii_digit)
        || (year_end > 4 && bytes.first() == Some(&b'0')) { return None; }
    let year: i32 = text.get(..year_end)?.parse().ok()?;
    if year <= 0 { return None; }
    let two = |start: usize| -> Option<u8> {
        let pair = bytes.get(start..start + 2)?;
        if !pair.iter().all(u8::is_ascii_digit) { return None; }
        Some((pair[0] - b'0') * 10 + pair[1] - b'0')
    };
    let month = two(year_end + 1)?;
    if bytes.get(year_end + 3) != Some(&b'-') { return None; }
    let day = two(year_end + 4)?;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let month_days = [31_u8, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if month == 0 || month > 12 || day == 0 || day > month_days[usize::from(month - 1)] { return None; }
    let prior_year = i64::from(year) - 1;
    let days = prior_year * 365 + prior_year / 4 - prior_year / 100 + prior_year / 400
        + month_days[..usize::from(month - 1)].iter().map(|&value| i64::from(value)).sum::<i64>() + i64::from(day - 1);
    let mut position = year_end + 6;
    let mut seconds = days * 86_400;
    let mut fraction = String::new();
    let kind = if bytes.get(position) == Some(&b'T') {
        let hour = two(position + 1)?;
        let minute = two(position + 4)?;
        let second = two(position + 7)?;
        if bytes.get(position + 3) != Some(&b':') || bytes.get(position + 6) != Some(&b':') || hour > 24 || minute > 59 || second > 59 { return None; }
        position += 9;
        if bytes.get(position) == Some(&b'.') {
            position += 1;
            let begin = position;
            while bytes.get(position).is_some_and(u8::is_ascii_digit) { position += 1; }
            if begin == position { return None; }
            fraction = text.get(begin..position)?.trim_end_matches('0').to_owned();
        }
        if hour == 24 && (minute != 0 || second != 0 || !fraction.is_empty()) { return None; }
        seconds += i64::from(hour) * 3_600 + i64::from(minute) * 60 + i64::from(second);
        PeriodDateKind::DateTime
    } else { PeriodDateKind::Date };
    let timezone_known = position < bytes.len();
    if let Some(&sign) = bytes.get(position) {
        if sign == b'Z' { position += 1; }
        else if sign == b'+' || sign == b'-' {
            let hour = two(position + 1)?;
            let minute = two(position + 4)?;
            if bytes.get(position + 3) != Some(&b':') || hour > 14 || minute > 59 || (hour == 14 && minute != 0) { return None; }
            let offset = i64::from(hour) * 3_600 + i64::from(minute) * 60;
            seconds += if sign == b'+' { -offset } else { offset };
            position += 6;
        } else { return None; }
    }
    if position != bytes.len() { return None; }
    Some((kind, DatePoint { seconds, fraction, timezone_known }))
}

fn definitely_after(end: &DatePoint, start: &DatePoint) -> bool {
    let slack = if end.timezone_known == start.timezone_known { 0 } else { 14 * 3_600 };
    let difference = end.seconds - start.seconds;
    difference > slack || (difference == slack && end.fraction > start.fraction)
}

fn decode_unit(xml: &XmlDocument<'_>, index: usize, digest: [u8; 32]) -> Result<XbrlUnit, XbrlError> {
    let node = &xml.nodes()[index];
    let id = required(node, "", "id", XbrlErrorKind::InvalidUnit)?;
    if !element_only(node) || node.children.is_empty() { return Err(error(node, XbrlErrorKind::InvalidUnit, "unit has no measures")); }
    let measures = if node.children.len() == 1 && is_name(&xml.nodes()[node.children[0]], INSTANCE, "divide") {
        let divide = &xml.nodes()[node.children[0]];
        if !element_only(divide) || divide.children.len() != 2
            || !is_name(&xml.nodes()[divide.children[0]], INSTANCE, "unitNumerator")
            || !is_name(&xml.nodes()[divide.children[1]], INSTANCE, "unitDenominator")
        { return Err(error(divide, XbrlErrorKind::InvalidUnit, "divide requires numerator then denominator")); }
        let numerator = decode_measures(xml, divide.children[0])?;
        let denominator = decode_measures(xml, divide.children[1])?;
        let denominator_set: BTreeSet<_> = denominator.iter().collect();
        if numerator.iter().any(|measure| denominator_set.contains(measure)) {
            return Err(error(divide, XbrlErrorKind::InvalidUnit, "divide repeats a measure on both sides"));
        }
        UnitMeasures::Divide { numerator, denominator }
    } else { UnitMeasures::Product(decode_measures(xml, index)?) };
    Ok(XbrlUnit { id: trim_xml(id).to_owned(), measures, locator: locator(xml, index, digest) })
}

fn decode_measures(xml: &XmlDocument<'_>, index: usize) -> Result<Vec<ExpandedName>, XbrlError> {
    let node = &xml.nodes()[index];
    if !element_only(node) || node.children.is_empty() { return Err(error(node, XbrlErrorKind::InvalidUnit, "unit requires one or more measure elements")); }
    let mut measures = Vec::new();
    for &child in &node.children {
        let measure = &xml.nodes()[child];
        if !is_name(measure, INSTANCE, "measure") || !measure.children.is_empty() {
            return Err(error(measure, XbrlErrorKind::InvalidUnit, "unit contains an unsupported measure"));
        }
        measures.push(measure.resolve_qname(trim_xml(&xml.text_content(child)?))?);
    }
    Ok(measures)
}

fn lookup_concept<'a, 'b>(bindings: &[&'a LoadedTaxonomy<'b>], name: &ExpandedName, node: &XmlNode) -> Result<&'a ConceptDeclaration, XbrlError> {
    let mut found = None;
    for package in bindings {
        if let Some(concept) = package.concept(name) {
            if let Some(previous) = found {
                if previous != concept { return Err(error(node, XbrlErrorKind::UnknownConcept, "schemaRefs disagree on a concept declaration")); }
            } else { found = Some(concept); }
        }
    }
    found.ok_or_else(|| error(node, XbrlErrorKind::UnknownConcept, "fact concept is absent from the declared pinned taxonomy"))
}

fn is_tuple(
    bindings: &[&LoadedTaxonomy<'_>], declaration: &ConceptDeclaration, node: &XmlNode,
    cache: &mut BTreeMap<ExpandedName, bool>, remaining: &mut usize,
) -> Result<bool, XbrlError> {
    if let Some(&tuple) = cache.get(&declaration.name) { return Ok(tuple); }
    let mut group = declaration.substitution_group.as_ref();
    let mut seen = BTreeSet::new();
    let mut chain = vec![&declaration.name];
    let tuple = loop {
        let Some(name) = group else { return Err(error(node, XbrlErrorKind::UnsupportedFact, "concept is not a declared XBRL item or tuple")); };
        if name.namespace == INSTANCE && name.local == "tuple" { break true; }
        if name.namespace == INSTANCE && name.local == "item" { break false; }
        if let Some(&tuple) = cache.get(name) { break tuple; }
        if !seen.insert(name) { return Err(error(node, XbrlErrorKind::UnsupportedFact, "cyclic concept substitution group")); }
        chain.push(name);
        group = lookup_concept(bindings, name, node)?.substitution_group.as_ref();
    };
    for name in chain {
        charge_bytes(name.namespace.len().saturating_add(name.local.len()), remaining, node)?;
        cache.insert(name.clone(), tuple);
    }
    Ok(tuple)
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Encoding { Decimal, Integer, Float, Fraction, Text, Unknown }

fn encoding(name: Option<&ExpandedName>) -> Encoding {
    let Some(name) = name else { return Encoding::Unknown; };
    let local = if name.namespace == INSTANCE { name.local.strip_suffix("ItemType").unwrap_or("") }
        else if name.namespace == XSD { &name.local } else { return Encoding::Unknown; };
    match local {
        "monetary" | "shares" | "pure" if name.namespace == INSTANCE => Encoding::Decimal,
        "decimal" => Encoding::Decimal,
        "integer" | "nonPositiveInteger" | "negativeInteger" | "long" | "int" | "short" | "byte"
        | "nonNegativeInteger" | "unsignedLong" | "unsignedInt" | "unsignedShort" | "unsignedByte" | "positiveInteger" => Encoding::Integer,
        "float" | "double" => Encoding::Float,
        "fraction" if name.namespace == INSTANCE => Encoding::Fraction,
        "string" | "boolean" | "hexBinary" | "base64Binary" | "anyURI" | "QName" | "duration"
        | "dateTime" | "time" | "date" | "gYearMonth" | "gYear" | "gMonthDay" | "gDay" | "gMonth"
        | "normalizedString" | "token" | "language" | "Name" | "NCName" => Encoding::Text,
        _ => Encoding::Unknown,
    }
}

#[allow(clippy::too_many_arguments)]
fn decode_fact<'a>(
    xml: &XmlDocument<'a>, index: usize, parent_tuple: Option<usize>, bindings: &[&LoadedTaxonomy<'_>],
    contexts: &[XbrlContext<'a>], context_ids: &BTreeMap<String, usize>, unit_ids: &BTreeMap<String, usize>, digest: [u8; 32], remaining: &mut usize,
    concept_kinds: &mut BTreeMap<ExpandedName, bool>,
) -> Result<XbrlFact<'a>, XbrlError> {
    let node = &xml.nodes()[index];
    let declaration = lookup_concept(bindings, &node.name, node)?;
    if let Some(type_name) = &declaration.type_name {
        charge_bytes(type_name.namespace.len().saturating_add(type_name.local.len()), remaining, node)?;
    }
    let language = effective_attribute(xml, index, XML, "lang");
    if let Some(language) = language {
        // Both the fact and its duplicate-aspect key retain the inherited value.
        charge_bytes(language.len().saturating_mul(2), remaining, node)?;
    }
    let language = language.map(str::to_owned);
    if let Some(override_type) = attr(node, XSI, "type") {
        let override_type = node.resolve_qname(trim_xml(override_type))?;
        if declaration.type_name.as_ref() != Some(&override_type) {
            return Err(error(node, XbrlErrorKind::UnsupportedFact, "xsi:type override requires schema derivation validation"));
        }
    }
    if declaration.abstract_ { return Err(error(node, XbrlErrorKind::InvalidFact, "abstract concept cannot occur as a fact")); }
    let tuple = is_tuple(bindings, declaration, node, concept_kinds, remaining)?;
    let context_ref = attr(node, "", "contextRef").map(|value| trim_xml(value).to_owned());
    let unit_ref = attr(node, "", "unitRef").map(|value| trim_xml(value).to_owned());
    let decimals = attr(node, "", "decimals").map(str::to_owned);
    let precision = attr(node, "", "precision").map(str::to_owned);
    let nil_lexical = attr(node, XSI, "nil").map(str::to_owned);
    let nil = match nil_lexical.as_deref().map(trim_xml) {
        None | Some("false" | "0") => false,
        Some("true" | "1") => true,
        _ => return Err(error(node, XbrlErrorKind::InvalidFact, "invalid xsi:nil boolean")),
    };
    let text = if tuple { String::new() } else { xml.text_content(index)? };
    if nil && (!declaration.nillable || !node.children.is_empty() || !text.is_empty()) {
        return Err(error(node, XbrlErrorKind::InvalidFact, "nil fact must be nillable and have no value content"));
    }
    if decimals.is_some() && precision.is_some() {
        return Err(error(node, XbrlErrorKind::InvalidFact, "fact cannot have both decimals and precision"));
    }
    if decimals.as_deref().is_some_and(|value| !valid_accuracy(value, false))
        || precision.as_deref().is_some_and(|value| !valid_accuracy(value, true))
    { return Err(error(node, XbrlErrorKind::InvalidFact, "invalid decimals or precision")); }
    let context_index = if tuple {
        if context_ref.is_some() || unit_ref.is_some() || decimals.is_some() || precision.is_some() || !element_only(node) {
            return Err(error(node, XbrlErrorKind::InvalidFact, "tuple has item attributes or mixed text"));
        }
        None
    } else {
        let reference = context_ref.as_deref().ok_or_else(|| error(node, XbrlErrorKind::UnknownContext, "item has no contextRef"))?;
        let context = *context_ids.get(reference).ok_or_else(|| error(node, XbrlErrorKind::UnknownContext, "contextRef does not identify an instance context"))?;
        match (declaration.period_type, &contexts[context].period) {
            (Some(PeriodType::Instant), XbrlPeriod::Instant(_))
            | (Some(PeriodType::Duration), XbrlPeriod::Duration { .. } | XbrlPeriod::Forever) => {}
            (None, _) => return Err(error(node, XbrlErrorKind::UnsupportedFact, "item declaration has no supported periodType")),
            _ => return Err(error(node, XbrlErrorKind::InvalidFact, "fact context does not match declared periodType")),
        }
        Some(context)
    };
    let unit_index = unit_ref.as_deref().map(|reference| unit_ids.get(reference).copied().ok_or_else(|| error(node, XbrlErrorKind::UnknownUnit, "unitRef does not identify an instance unit"))).transpose()?;
    let encoding = encoding(declaration.type_name.as_ref());
    let numeric = matches!(encoding, Encoding::Decimal | Encoding::Integer | Encoding::Float | Encoding::Fraction)
        || (encoding == Encoding::Unknown && unit_ref.is_some());
    if !tuple && ((numeric && unit_ref.is_none()) || (encoding == Encoding::Text && unit_ref.is_some())) {
        return Err(error(node, XbrlErrorKind::InvalidFact, "unitRef disagrees with the fact datatype"));
    }
    let accuracy = decimals.is_some() || precision.is_some();
    if !tuple && ((nil || encoding == Encoding::Fraction || !numeric) && accuracy
        || (numeric && !nil && encoding != Encoding::Fraction && !accuracy))
    { return Err(error(node, XbrlErrorKind::InvalidFact, "accuracy attributes disagree with numeric/nil/fraction state")); }
    let value = if tuple { XbrlValue::Tuple { children: Vec::new() } }
    else if nil { XbrlValue::Nil }
    else if encoding == Encoding::Fraction { decode_fraction(xml, index)? }
    else {
        if !node.children.is_empty() { return Err(error(node, XbrlErrorKind::UnsupportedFact, "non-fraction item must have simple content")); }
        match encoding {
            Encoding::Decimal | Encoding::Integer | Encoding::Float => {
                let token = trim_xml(&text);
                if token.is_empty() {
                    XbrlValue::BlankNumeric
                } else {
                    let number = parse_numeric(token, encoding).ok_or_else(|| error(node, XbrlErrorKind::InvalidFact, "invalid or unsupported numeric lexical token"))?;
                    if encoding == Encoding::Integer
                        && !declaration.type_name.as_ref().and_then(builtin_type_local).is_none_or(|local| integer_in_value_space(local, &number)) {
                        return Err(error(node, XbrlErrorKind::InvalidFact, "integer outside the declared built-in type's value space"));
                    }
                    XbrlValue::Numeric(number)
                }
            }
            Encoding::Text => XbrlValue::Text,
            _ => XbrlValue::UnvalidatedSimple,
        }
    };
    Ok(XbrlFact {
        concept: node.name.clone(), declared_type: declaration.type_name.clone(),
        id: attr(node, "", "id").map(|value| trim_xml(value).to_owned()), context_ref, context_index,
        unit_ref, unit_index, parent_tuple, raw_lexical_token: raw_inner(xml, node), text, nil, nil_lexical,
        decimals, precision, language, value, locator: locator(xml, index, digest),
    })
}

/// The XSD or XBRL-instance built-in type name that `encoding` classifies.
fn builtin_type_local(name: &ExpandedName) -> Option<&str> {
    if name.namespace == INSTANCE { name.local.strip_suffix("ItemType") }
    else if name.namespace == XSD { Some(&name.local) } else { None }
}

/// Built-in XSD integer subtypes keep their sign and range facets: a lexically
/// valid integer outside them is not a value of the declared type.
fn integer_in_value_space(type_local: &str, token: &NumericToken) -> bool {
    let NumericToken::Finite { negative, coefficient, exponent } = token else { return false; };
    let zero = coefficient == "0";
    let (min, max): (i128, i128) = match type_local {
        "nonPositiveInteger" => return *negative || zero,
        "negativeInteger" => return *negative && !zero,
        "nonNegativeInteger" => return !*negative,
        "positiveInteger" => return !*negative && !zero,
        "long" => (i64::MIN.into(), i64::MAX.into()),
        "int" => (i32::MIN.into(), i32::MAX.into()),
        "short" => (i16::MIN.into(), i16::MAX.into()),
        "byte" => (i8::MIN.into(), i8::MAX.into()),
        "unsignedLong" => (0, u64::MAX.into()),
        "unsignedInt" => (0, u32::MAX.into()),
        "unsignedShort" => (0, u16::MAX.into()),
        "unsignedByte" => (0, u8::MAX.into()),
        _ => return true,
    };
    // Integer tokens carry no fraction, so the exponent counts trailing zeros.
    let magnitude = u32::try_from(*exponent).ok()
        .and_then(|power| coefficient.parse::<i128>().ok()?.checked_mul(10_i128.checked_pow(power)?));
    let Some(magnitude) = magnitude else { return false; };
    let value = if *negative { -magnitude } else { magnitude };
    (min..=max).contains(&value)
}

fn valid_accuracy(value: &str, non_negative: bool) -> bool {
    let value = trim_xml(value);
    if value == "INF" { return true; }
    let (negative, digits) = if let Some(digits) = value.strip_prefix('-') { (true, digits) }
        else { (false, value.strip_prefix('+').unwrap_or(value)) };
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
        && (!non_negative || !negative || digits.bytes().all(|byte| byte == b'0'))
}

fn parse_numeric(text: &str, encoding: Encoding) -> Option<NumericToken> {
    if encoding == Encoding::Float {
        match text { "INF" => return Some(NumericToken::PositiveInfinity), "-INF" => return Some(NumericToken::NegativeInfinity), "NaN" => return Some(NumericToken::NaN), _ => {} }
    }
    let (negative, unsigned) = if let Some(body) = text.strip_prefix('-') { (true, body) }
        else { (false, text.strip_prefix('+').unwrap_or(text)) };
    let exponent_position = unsigned.bytes().position(|byte| byte == b'e' || byte == b'E');
    let (mantissa, exponent) = if let Some(position) = exponent_position {
        if encoding != Encoding::Float { return None; }
        let power = &unsigned[position + 1..];
        let digits = power.strip_prefix(['+', '-']).unwrap_or(power);
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) { return None; }
        (&unsigned[..position], power.parse::<i64>().ok()?)
    } else { (unsigned, 0_i64) };
    let mut decimal = false;
    let mut fractional_digits = 0_i64;
    let mut coefficient = String::with_capacity(mantissa.len());
    for byte in mantissa.bytes() {
        if byte == b'.' && !decimal && encoding != Encoding::Integer { decimal = true; }
        else if byte.is_ascii_digit() {
            coefficient.push(char::from(byte));
            if decimal { fractional_digits = fractional_digits.checked_add(1)?; }
        } else { return None; }
    }
    if coefficient.is_empty() { return None; }
    let trimmed = coefficient.trim_start_matches('0');
    if trimmed.is_empty() { return Some(NumericToken::Finite { negative: false, coefficient: "0".to_owned(), exponent: 0 }); }
    let trailing = trimmed.len() - trimmed.trim_end_matches('0').len();
    let exponent = exponent.checked_sub(fractional_digits)?.checked_add(i64::try_from(trailing).ok()?)?;
    Some(NumericToken::Finite { negative, coefficient: trimmed[..trimmed.len() - trailing].to_owned(), exponent })
}

fn decode_fraction(xml: &XmlDocument<'_>, index: usize) -> Result<XbrlValue, XbrlError> {
    let node = &xml.nodes()[index];
    if !element_only(node) || node.children.len() != 2
        || !is_name(&xml.nodes()[node.children[0]], INSTANCE, "numerator")
        || !is_name(&xml.nodes()[node.children[1]], INSTANCE, "denominator")
    { return Err(error(node, XbrlErrorKind::InvalidFact, "fraction requires numerator then denominator")); }
    let parse = |child: usize| -> Result<NumericToken, XbrlError> {
        let part = &xml.nodes()[child];
        if !part.children.is_empty() { return Err(error(part, XbrlErrorKind::InvalidFact, "fraction part must have simple content")); }
        parse_numeric(trim_xml(&xml.text_content(child)?), Encoding::Decimal).ok_or_else(|| error(part, XbrlErrorKind::InvalidFact, "fraction part is not a finite decimal"))
    };
    let numerator = parse(node.children[0])?;
    let denominator = parse(node.children[1])?;
    if matches!(&denominator, NumericToken::Finite { coefficient, .. } if coefficient == "0") {
        return Err(error(node, XbrlErrorKind::InvalidFact, "fraction denominator must be nonzero"));
    }
    Ok(XbrlValue::Fraction { numerator, denominator })
}

#[derive(Default)]
struct FootnoteTotals { notes: usize, arcs: usize, relationships: usize }

// The inputs include both document-wide budgets; keeping them explicit avoids
// resetting a limit for each extended link or losing the shared ID namespace.
#[allow(clippy::too_many_arguments)]
fn decode_footnote_link<'a>(
    xml: &XmlDocument<'a>, index: usize, fact_ids: &BTreeMap<String, usize>, digest: [u8; 32],
    limits: XbrlLimits, totals: &mut FootnoteTotals, ids: &mut BTreeSet<String>, remaining: &mut usize,
) -> Result<FootnoteLink<'a>, XbrlError> {
    let node = &xml.nodes()[index];
    register_id(node, ids)?;
    require_xlink(node, "extended")?;
    if !element_only(node) { return Err(error(node, XbrlErrorKind::InvalidFootnote, "footnoteLink has unexpected text")); }
    let mut link = FootnoteLink { role: attr(node, XLINK, "role").map(str::to_owned), locators: Vec::new(), footnotes: Vec::new(), arcs: Vec::new(), relationships: Vec::new(), title_nodes: Vec::new(), locator: locator(xml, index, digest) };
    let mut endpoints: BTreeMap<String, Vec<FootnoteEndpoint>> = BTreeMap::new();
    for &child in &node.children {
        let part = &xml.nodes()[child];
        register_id(part, ids)?;
        if is_name(part, LINKBASE, "loc") {
            require_xlink(part, "locator")?;
            require_empty(part, XbrlErrorKind::InvalidFootnote)?;
            let label = xlink_label(part, "label")?;
            let href = required(part, XLINK, "href", XbrlErrorKind::InvalidFootnote)?;
            if effective_base(xml, child, remaining)?.is_some_and(|base| !base.is_empty()) {
                return Err(error(part, XbrlErrorKind::UnsupportedReference, "footnote locator under xml:base requires an explicit document identity"));
            }
            let id = trim_xml(href).strip_prefix('#').filter(|id| is_ncname(id))
                .ok_or_else(|| error(part, XbrlErrorKind::UnsupportedReference, "only same-instance ID footnote locators are supported"))?;
            let fact_index = *fact_ids.get(id).ok_or_else(|| error(part, XbrlErrorKind::InvalidFootnote, "footnote locator does not identify an instance fact"))?;
            endpoints.entry(label.to_owned()).or_default().push(FootnoteEndpoint::Fact(fact_index));
            link.locators.push(FootnoteLocator { label: label.to_owned(), href: href.to_owned(), fact_index, locator: locator(xml, child, digest) });
        } else if is_name(part, LINKBASE, "footnote") {
            require_xlink(part, "resource")?;
            totals.notes = totals.notes.saturating_add(1);
            check_count(totals.notes, limits.max_footnotes, XbrlResource::Footnotes, part)?;
            let label = xlink_label(part, "label")?;
            let language = required(part, XML, "lang", XbrlErrorKind::InvalidFootnote)?;
            if part.children.iter().any(|&element| xml.nodes()[element].name.namespace != XHTML) {
                return Err(error(part, XbrlErrorKind::InvalidFootnote, "footnote markup must be XHTML"));
            }
            endpoints.entry(label.to_owned()).or_default().push(FootnoteEndpoint::Footnote(link.footnotes.len()));
            link.footnotes.push(Footnote { id: attr(part, "", "id").map(str::to_owned), label: label.to_owned(), role: attr(part, XLINK, "role").map(str::to_owned), language: language.to_owned(), text: xml.text_content(child)?, raw_inner_xml: raw_inner(xml, part), locator: locator(xml, child, digest) });
        } else if is_name(part, LINKBASE, "footnoteArc") {
            require_xlink(part, "arc")?;
            totals.arcs = totals.arcs.saturating_add(1);
            check_count(totals.arcs, limits.max_footnote_arcs, XbrlResource::FootnoteArcs, part)?;
            if !element_only(part) || part.children.iter().any(|&element| attr(&xml.nodes()[element], XLINK, "type") != Some("title")) {
                return Err(error(part, XbrlErrorKind::InvalidFootnote, "unsupported footnote arc content"));
            }
            let from = xlink_label(part, "from")?;
            let to = xlink_label(part, "to")?;
            let arcrole = required(part, XLINK, "arcrole", XbrlErrorKind::InvalidFootnote)?;
            let order = attr(part, "", "order").map(str::to_owned);
            if order.as_deref().is_some_and(|value| parse_numeric(trim_xml(value), Encoding::Decimal).is_none()) {
                return Err(error(part, XbrlErrorKind::InvalidFootnote, "footnote arc order must be decimal"));
            }
            let priority = attr(part, "", "priority").map(str::to_owned);
            if priority.as_deref().is_some_and(|value| trim_xml(value) == "INF" || !valid_accuracy(value, false)) {
                return Err(error(part, XbrlErrorKind::InvalidFootnote, "footnote arc priority must be integer"));
            }
            let use_ = match attr(part, "", "use").map(trim_xml) {
                None | Some("optional") => FootnoteArcUse::Optional,
                Some("prohibited") => FootnoteArcUse::Prohibited,
                _ => return Err(error(part, XbrlErrorKind::InvalidFootnote, "invalid footnote arc use")),
            };
            link.arcs.push(FootnoteArc { from: from.to_owned(), to: to.to_owned(), arcrole: arcrole.to_owned(), order, priority, use_, locator: locator(xml, child, digest) });
        } else if attr(part, XLINK, "type") == Some("title") { link.title_nodes.push(child); }
        else { return Err(error(part, XbrlErrorKind::InvalidFootnote, "unsupported footnote link child")); }
    }
    for (arc_index, arc) in link.arcs.iter().enumerate() {
        let from = endpoints.get(&arc.from).ok_or_else(|| error(node, XbrlErrorKind::InvalidFootnote, "footnote arc has an unknown from label"))?;
        let to = endpoints.get(&arc.to).ok_or_else(|| error(node, XbrlErrorKind::InvalidFootnote, "footnote arc has an unknown to label"))?;
        let added = from.len().checked_mul(to.len()).and_then(|count| totals.relationships.checked_add(count))
            .ok_or_else(|| error(node, XbrlErrorKind::ResourceLimit(XbrlResource::FootnoteRelationships), "footnote relationship expansion overflow"))?;
        check_count(added, limits.max_footnote_relationships, XbrlResource::FootnoteRelationships, node)?;
        totals.relationships = added;
        for &source in from {
            for &target in to {
                if arc.arcrole == FACT_FOOTNOTE && (!matches!(source, FootnoteEndpoint::Fact(_)) || !matches!(target, FootnoteEndpoint::Footnote(_))) {
                    return Err(error(node, XbrlErrorKind::InvalidFootnote, "fact-footnote arc must connect a fact to a footnote"));
                }
                link.relationships.push(FootnoteRelationship { from: source, to: target, arc_index });
            }
        }
    }
    Ok(link)
}

fn xlink_label<'a>(node: &'a XmlNode, local: &str) -> Result<&'a str, XbrlError> {
    let label = trim_xml(required(node, XLINK, local, XbrlErrorKind::InvalidFootnote)?);
    if !is_ncname(label) { return Err(error(node, XbrlErrorKind::InvalidFootnote, "XLink label must be an NCName")); }
    Ok(label)
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
struct DuplicateKey { concept: ExpandedName, context: usize, unit: Option<usize>, parent: Option<usize>, language: Option<String> }

fn group_duplicates(
    xml: &XmlDocument<'_>, contexts: &[XbrlContext<'_>], units: &[XbrlUnit], facts: &[XbrlFact<'_>], max_bytes: usize,
) -> Result<Vec<DuplicateGroup>, XbrlError> {
    let mut remaining = max_bytes;
    let mut context_keys = BTreeMap::new();
    let mut context_classes = Vec::new();
    for context in contexts {
        let mut key = KeyWriter::new(&mut remaining, &xml.nodes()[context.locator.node_index]);
        key.string(&collapse_xml(&context.entity.scheme))?;
        key.string(&collapse_xml(&context.entity.identifier))?;
        match &context.period {
            XbrlPeriod::Forever => key.string("forever")?,
            XbrlPeriod::Instant(instant) => { key.string("instant")?; key.date(instant, true)?; }
            XbrlPeriod::Duration { start, end } => { key.string("duration")?; key.date(start, false)?; key.date(end, true)?; }
        }
        key.container(xml, context.segment.as_ref())?;
        key.container(xml, context.scenario.as_ref())?;
        let next = context_keys.len();
        let class = *context_keys.entry(key.bytes).or_insert(next);
        context_classes.push(class);
    }
    let mut unit_keys = BTreeMap::new();
    let mut unit_classes = Vec::new();
    for unit in units {
        let (mut numerator, mut denominator) = match &unit.measures {
            UnitMeasures::Product(measures) => (measures.clone(), Vec::new()),
            UnitMeasures::Divide { numerator, denominator } => (numerator.clone(), denominator.clone()),
        };
        numerator.sort(); denominator.sort();
        let mut key = KeyWriter::new(&mut remaining, &xml.nodes()[unit.locator.node_index]);
        for measure in numerator { key.name(&measure)?; }
        key.string("/")?;
        for measure in denominator { key.name(&measure)?; }
        let next = unit_keys.len();
        unit_classes.push(*unit_keys.entry(key.bytes).or_insert(next));
    }
    let mut groups: BTreeMap<DuplicateKey, Vec<usize>> = BTreeMap::new();
    for (index, fact) in facts.iter().enumerate() {
        let Some(context) = fact.context_index else { continue; };
        // Language is a duplicate aspect of non-numeric facts only. Numeric items
        // (which always carry a unit) with equal concept, context, unit and parent
        // are duplicates whatever their inherited xml:lang.
        let language = if fact.unit_index.is_some() { None }
            else { fact.language.as_deref().filter(|tag| !tag.is_empty()).map(str::to_ascii_lowercase) };
        groups.entry(DuplicateKey { concept: fact.concept.clone(), context: context_classes[context], unit: fact.unit_index.map(|unit| unit_classes[unit]), parent: fact.parent_tuple, language }).or_default().push(index);
    }
    let mut duplicates = Vec::new();
    for indices in groups.into_values().filter(|indices| indices.len() > 1) {
        let mut status = DuplicateStatus::Identical;
        let first = &facts[indices[0]];
        for &index in &indices[1..] {
            let candidate = &facts[index];
            let comparison = duplicate_status(first, candidate);
            if comparison == DuplicateStatus::Conflicting { status = comparison; break; }
            if comparison == DuplicateStatus::RequiresAnalysis { status = comparison; }
        }
        // Comparing to the first member suffices to detect differing nil states.
        // An exact disagreement between two later members must also be flagged.
        let mut exact: Option<&NumericToken> = None;
        for &index in &indices {
            let fact = &facts[index];
            if is_exact(fact)
                && let XbrlValue::Numeric(value @ NumericToken::Finite { .. }) = &fact.value
            {
                if exact.is_some_and(|prior| prior != value) { status = DuplicateStatus::Conflicting; break; }
                exact = Some(value);
            }
        }
        duplicates.push(DuplicateGroup { fact_indices: indices, status });
    }
    duplicates.sort_by_key(|group| group.fact_indices[0]);
    Ok(duplicates)
}

fn is_exact(fact: &XbrlFact<'_>) -> bool {
    fact.decimals.as_deref().map(trim_xml) == Some("INF") || fact.precision.as_deref().map(trim_xml) == Some("INF")
}

fn duplicate_status(left: &XbrlFact<'_>, right: &XbrlFact<'_>) -> DuplicateStatus {
    if left.nil != right.nil { return DuplicateStatus::Conflicting; }
    if left.value == right.value && left.decimals == right.decimals && left.precision == right.precision
        && (matches!(left.value, XbrlValue::Nil | XbrlValue::BlankNumeric | XbrlValue::Numeric(_)) || left.text == right.text)
        && !matches!(left.value, XbrlValue::Numeric(NumericToken::NaN))
    { return DuplicateStatus::Identical; }
    if is_exact(left) && is_exact(right)
        && matches!(left.value, XbrlValue::Numeric(NumericToken::Finite { .. }))
        && matches!(right.value, XbrlValue::Numeric(NumericToken::Finite { .. }))
        && left.value != right.value
    { DuplicateStatus::Conflicting } else { DuplicateStatus::RequiresAnalysis }
}

struct KeyWriter<'a> { bytes: Vec<u8>, remaining: &'a mut usize, node: &'a XmlNode }

impl<'a> KeyWriter<'a> {
    fn new(remaining: &'a mut usize, node: &'a XmlNode) -> Self { Self { bytes: Vec::new(), remaining, node } }
    fn string(&mut self, text: &str) -> Result<(), XbrlError> {
        let count = text.len().checked_add(8).ok_or_else(|| error(self.node, XbrlErrorKind::ResourceLimit(XbrlResource::CanonicalBytes), "canonical key size overflow"))?;
        if count > *self.remaining { return Err(error(self.node, XbrlErrorKind::ResourceLimit(XbrlResource::CanonicalBytes), "canonical key budget exceeded")); }
        *self.remaining -= count;
        self.bytes.extend_from_slice(&(text.len() as u64).to_be_bytes());
        self.bytes.extend_from_slice(text.as_bytes());
        Ok(())
    }
    fn name(&mut self, name: &ExpandedName) -> Result<(), XbrlError> { self.string(&name.namespace)?; self.string(&name.local) }
    fn tag(&mut self, value: u8) -> Result<(), XbrlError> {
        charge_bytes(1, self.remaining, self.node)?;
        self.bytes.push(value);
        Ok(())
    }
    fn qname_bindings(&mut self, node: &XmlNode, value: &str) -> Result<(), XbrlError> {
        // A custom typed domain may itself contain QName-valued text/attributes.
        // Without full XSD typing, keep their namespace interpretation distinct
        // conservatively instead of declaring two ambiguous contexts identical.
        for (position, atom) in value.split([' ', '\t', '\r', '\n']).enumerate() {
            let (prefix, local) = atom.split_once(':').unwrap_or(("", atom));
            if !is_ncname(local) || (!prefix.is_empty() && !is_ncname(prefix)) { continue; }
            self.tag(4)?;
            self.string(&position.to_string())?;
            self.string(node.namespaces.get(prefix).map_or("", String::as_str))?;
        }
        self.tag(5)
    }
    fn text_parts(&mut self, node: &XmlNode, parts: &[XmlContent]) -> Result<(), XbrlError> {
        let length = parts.iter().filter_map(|part| match part { XmlContent::Text { value, .. } => Some(value.len()), _ => None }).try_fold(0_usize, usize::checked_add)
            .ok_or_else(|| error(self.node, XbrlErrorKind::ResourceLimit(XbrlResource::CanonicalBytes), "canonical text length overflow"))?;
        if length == 0 { return Ok(()); }
        self.tag(2)?;
        charge_bytes(length.saturating_mul(2).saturating_add(8), self.remaining, self.node)?;
        self.bytes.extend_from_slice(&(length as u64).to_be_bytes());
        let mut value_text = String::with_capacity(length);
        for part in parts {
            if let XmlContent::Text { value, .. } = part {
                self.bytes.extend_from_slice(value.as_bytes());
                value_text.push_str(value);
            }
        }
        self.qname_bindings(node, &value_text)
    }
    fn date(&mut self, date: &PeriodDate, end_of_day: bool) -> Result<(), XbrlError> {
        let (_, mut point) = parse_date(trim_xml(&date.lexical)).ok_or_else(|| error(self.node, XbrlErrorKind::UnsupportedContext, "invalid period during canonicalization"))?;
        if end_of_day && date.kind == PeriodDateKind::Date { point.seconds += 86_400; }
        self.string(if point.timezone_known { "known" } else { "unspecified" })?;
        self.string(&point.seconds.to_string())?;
        self.string(&point.fraction)
    }
    fn container(&mut self, xml: &XmlDocument<'_>, container: Option<&ContextContainer<'_>>) -> Result<(), XbrlError> {
        let Some(container) = container else { return self.string("absent"); };
        self.string("container")?;
        // Each member is encoded (and charged to the budget) separately. A
        // container holding only recognized dimension members is an unordered set
        // of axis/member pairs, so those encodings are sorted; any opaque
        // extension content keeps the whole container in source order.
        let pure = container.members.iter().all(|member| !matches!(member, ContextMember::Other(_)));
        let mut encoded = Vec::with_capacity(container.members.len());
        for member in &container.members {
            let outer = std::mem::take(&mut self.bytes);
            let written = match member {
                ContextMember::Explicit { dimension, member, .. } => self.string("explicit").and_then(|()| self.name(dimension)).and_then(|()| self.name(member)),
                ContextMember::Typed { dimension, domain_node, .. } => self.string("typed").and_then(|()| self.name(dimension)).and_then(|()| self.element(xml, *domain_node)),
                ContextMember::Other(fragment) => self.string("other").and_then(|()| self.element(xml, fragment.locator.node_index)),
            };
            encoded.push(std::mem::replace(&mut self.bytes, outer));
            written?;
        }
        if pure { encoded.sort(); }
        for member in encoded { self.bytes.extend_from_slice(&member); }
        self.string("end-container")
    }
    fn element(&mut self, xml: &XmlDocument<'_>, index: usize) -> Result<(), XbrlError> {
        // Iterative traversal keeps the XML depth budget from becoming a call-stack budget.
        enum Event { Element(usize), Content { node: usize, offset: usize } }
        let mut pending = vec![Event::Element(index)];
        while let Some(event) = pending.pop() {
            match event {
                Event::Element(index) => {
                    let node = &xml.nodes()[index];
                    self.tag(1)?; self.name(&node.name)?;
                    let mut attributes: Vec<_> = node.attributes.iter().collect();
                    attributes.sort_by(|left, right| left.name.cmp(&right.name));
                    self.string(&attributes.len().to_string())?;
                    for attribute in attributes {
                        self.name(&attribute.name)?;
                        self.string(&attribute.value)?;
                        self.qname_bindings(node, &attribute.value)?;
                    }
                    pending.push(Event::Content { node: index, offset: 0 });
                }
                Event::Content { node, offset } => {
                    let content = &xml.nodes()[node].content;
                    let mut end = offset;
                    while end < content.len() && !matches!(content[end], XmlContent::Element { .. }) { end += 1; }
                    // CDATA delimiters, comments and processing instructions never
                    // create a different typed-domain value or erase source bytes.
                    self.text_parts(&xml.nodes()[node], &content[offset..end])?;
                    if let Some(XmlContent::Element { node: child }) = content.get(end) {
                        pending.push(Event::Content { node, offset: end + 1 });
                        pending.push(Event::Element(*child));
                    } else {
                        self.tag(3)?;
                    }
                }
            }
        }
        Ok(())
    }
}
