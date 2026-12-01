//! Pinned, local-only XBRL taxonomy discovery. This module performs no I/O.
//!
//! Discovery follows XBRL 2.1 sections 3.1 and 5, XML Schema 1.0 section 4.2,
//! and RFC 3986 section 5.2. It extracts declarations and preserves linkbases;
//! it is not an XML Schema validator or a calculation-linkbase evaluator.
//! Every dependency must be present, with matching bytes, in the same admitted
//! package. A package for a later vintage never supplies a missing dependency.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::ops::Range;

use crate::sha256::sha256_bytes;
use crate::xml::{ExpandedName, XmlDocument, XmlError, XmlLimits, XmlNode, is_ncname, parse_xml};

const XS: &str = "http://www.w3.org/2001/XMLSchema";
const LINK: &str = "http://www.xbrl.org/2003/linkbase";
const XLINK: &str = "http://www.w3.org/1999/xlink";
const XBRLI: &str = "http://www.xbrl.org/2003/instance";
const XBRLDT: &str = "http://xbrl.org/2005/xbrldt";
const XML: &str = "http://www.w3.org/XML/1998/namespace";
const MANIFEST_DOMAIN: &[u8] = b"fpline-xbrl.taxonomy-manifest\0\x01";
const URI_HARD_LIMIT: usize = 65_536;

/// Bytes and their owner-supplied expected content digest. `uri` is the exact
/// document URI used by local discovery, not a filesystem path to open.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PinnedResource<'a> {
    pub uri: &'a str,
    pub bytes: &'a [u8],
    pub sha256: [u8; 32],
}

/// A vintage's immutable local resource manifest. `package_sha256` is the
/// canonical manifest digest defined by [`package_manifest_sha256`]; it is NOT
/// a ZIP/archive digest. Archive acquisition and authority remain upstream.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PinnedTaxonomyPackage<'a> {
    pub package_id: &'a str,
    pub version: &'a str,
    pub entrypoint: &'a str,
    pub resources: &'a [PinnedResource<'a>],
    pub package_sha256: [u8; 32],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaxonomyResource {
    Packages, Resources, TotalBytes, ResourceBytes, UriBytes, Dependencies,
    Concepts, GraphVisits, MetadataBytes, Allocation,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnknownTaxonomyReason {
    UnregisteredEntrypoint,
    UnregisteredResource,
    MissingDeclaredEntrypoint,
    PackageManifestDigest,
    ResourceDigest,
}

/// Diagnostics contain bounded coordinates and static text, not copied input.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TaxonomyError {
    UnknownTaxonomy { reason: UnknownTaxonomyReason, resource: Option<usize> },
    InvalidPackage { resource: Option<usize>, detail: &'static str },
    DuplicateEntrypoint,
    MissingResource { resource: usize, offset: usize },
    MalformedXml { resource: usize, error: XmlError },
    InvalidSchema { resource: usize, offset: usize, detail: &'static str },
    InvalidLinkbase { resource: usize, offset: usize, detail: &'static str },
    UnsupportedSchema { resource: usize, offset: usize, detail: &'static str },
    NamespaceMismatch { resource: usize, offset: usize },
    DuplicateConcept { resource: usize, offset: usize },
    InvalidUri { detail: &'static str },
    ResourceLimit(TaxonomyResource),
}

impl fmt::Display for TaxonomyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "taxonomy: {self:?}")
    }
}
impl std::error::Error for TaxonomyError {}

/// Limits apply to the whole set, including unreachable manifest resources.
/// Per-document XML allocations are additionally bounded by `xml`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TaxonomyLimits {
    pub max_packages: usize,
    pub max_resources: usize,
    pub max_total_bytes: usize,
    pub max_resource_bytes: usize,
    pub max_uri_bytes: usize,
    pub max_dependencies: usize,
    pub max_concepts: usize,
    pub max_graph_visits: usize,
    pub max_metadata_bytes: usize,
    pub xml: XmlLimits,
}

impl Default for TaxonomyLimits {
    fn default() -> Self {
        Self {
            max_packages: 64,
            max_resources: 4096,
            max_total_bytes: 128 * 1024 * 1024,
            max_resource_bytes: 16 * 1024 * 1024,
            max_uri_bytes: 8192,
            max_dependencies: 65_536,
            max_concepts: 250_000,
            max_graph_visits: 131_072,
            max_metadata_bytes: 64 * 1024 * 1024,
            xml: XmlLimits::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PeriodType { Instant, Duration }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Balance { Debit, Credit }

/// A global XSD element declaration. Names are expanded at the declaration's
/// scope, including chameleon-include namespace adoption. Raw source survives.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConceptDeclaration {
    pub name: ExpandedName,
    pub type_name: Option<ExpandedName>,
    pub substitution_group: Option<ExpandedName>,
    pub period_type: Option<PeriodType>,
    pub balance: Option<Balance>,
    pub abstract_: bool,
    pub nillable: bool,
    pub id: Option<String>,
    pub typed_domain_ref: Option<String>,
    pub source_uri: String,
    pub element_path: String,
    pub range: Range<usize>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaxonomyDocumentKind { Schema, Linkbase }

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResourcePin<'a> {
    pub uri: String,
    pub sha256: [u8; 32],
    /// Supplied bytes remain available even outside the entrypoint's graph.
    /// This does not make an unrelated frozen oracle a decoder entrypoint.
    pub bytes: &'a [u8],
}

/// An entire linkbase or an extended link embedded in XSD annotation/appinfo.
/// `range` addresses the original document bytes, including its outer element.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinkbaseSection {
    pub range: Range<usize>,
    pub element_path: String,
    pub role: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TaxonomyDocument<'a> {
    pub uri: String,
    pub bytes: &'a [u8],
    pub sha256: [u8; 32],
    pub kind: TaxonomyDocumentKind,
    pub target_namespace: Option<String>,
    pub effective_namespaces: Vec<String>,
    pub linkbases: Vec<LinkbaseSection>,
    // Built once during bounded admission; direct instance references must not
    // reparse a complete schema for every roleRef or linkbaseRef occurrence.
    fragments: BTreeMap<String, FragmentTarget>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DependencyKind {
    Import, Include, SchemaRef, LinkbaseRef, Locator, RoleRef, ArcroleRef,
    TypedDomainRef,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TaxonomyDependency {
    pub source_uri: String,
    pub target_uri: String,
    pub kind: DependencyKind,
    /// Original attribute value before URI resolution, retained verbatim.
    pub reference: String,
    pub fragment: Option<String>,
    pub element_path: String,
    pub offset: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LoadedTaxonomy<'a> {
    pub package_id: String,
    pub version: String,
    pub entrypoint: String,
    pub package_sha256: [u8; 32],
    pub entrypoint_sha256: [u8; 32],
    /// All pins were checked, even if the resource is outside this entry's DTS.
    pub pins: Vec<ResourcePin<'a>>,
    /// Only documents reached from this exact entrypoint; sorted by URI.
    pub resources: Vec<TaxonomyDocument<'a>>,
    pub dependencies: Vec<TaxonomyDependency>,
    pub concepts: BTreeMap<ExpandedName, ConceptDeclaration>,
}

impl<'a> LoadedTaxonomy<'a> {
    pub fn concept(&self, name: &ExpandedName) -> Option<&ConceptDeclaration> {
        self.concepts.get(name)
    }

    /// A raw, verified document in this entrypoint's discovered graph.
    pub fn resource(&self, uri: &str) -> Option<&TaxonomyDocument<'a>> {
        self.resources.binary_search_by(|item| item.uri.as_str().cmp(uri))
            .ok().and_then(|index| self.resources.get(index))
    }

    pub fn contains_resource(&self, uri: &str) -> bool { self.resource(uri).is_some() }

    /// Resolve an already XML-base-resolved reference to an actual element in
    /// this entrypoint's verified graph. The exact document URI is never
    /// rewritten. `role_uri` is the source roleRef/@roleURI or
    /// arcroleRef/@arcroleURI, not linkbaseRef/@xlink:role.
    ///
    /// A shorthand XML-ID fragment must exist and identify the correct target
    /// QName. Role references additionally require an agreeing role declaration
    /// in schema annotation/appinfo. Non-ID XPointer expressions are refused.
    pub fn validate_reference(
        &self, href: &str, kind: DependencyKind, role_uri: Option<&str>,
    ) -> Result<&TaxonomyDocument<'a>, TaxonomyError> {
        let parsed = UriParts::parse(href)?;
        let document_uri = href.split_once('#').map_or(href, |(uri, _)| uri);
        let index = self.resources.binary_search_by(|item| item.uri.as_str().cmp(document_uri))
            .map_err(|_| TaxonomyError::UnknownTaxonomy {
                reason: UnknownTaxonomyReason::UnregisteredResource, resource: None,
            })?;
        let document = &self.resources[index];
        validate_target(kind, parsed.fragment, document.kind, &document.fragments, role_uri, index, 0)?;
        Ok(document)
    }
}

/// A set can only be populated through byte-verifying admission. Callers cannot
/// replace a verified package or insert a synthetic LoadedTaxonomy afterward.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TaxonomySet<'a> {
    packages: BTreeMap<String, LoadedTaxonomy<'a>>,
}

impl<'a> TaxonomySet<'a> {
    pub fn empty() -> Self { Self::default() }

    pub fn load(
        packages: &[PinnedTaxonomyPackage<'a>], limits: TaxonomyLimits,
    ) -> Result<Self, TaxonomyError> {
        if packages.len() > limits.max_packages {
            return Err(TaxonomyError::ResourceLimit(TaxonomyResource::Packages));
        }
        let mut result = Self::empty();
        let mut budget = TaxonomyParseAccounting::new(limits);
        for package in packages {
            if result.packages.contains_key(package.entrypoint) {
                return Err(TaxonomyError::DuplicateEntrypoint);
            }
            let loaded = load_package(package, &mut budget)?;
            let key = budget.string(package.entrypoint)?;
            result.packages.insert(key, loaded);
        }
        Ok(result)
    }

    /// Exact matching only. This does not infer a vintage, rewrite a schemaRef,
    /// or substitute another package, frozen census linkbase, or latest version.
    pub fn resolve(&self, schema_ref: &str) -> Result<&LoadedTaxonomy<'a>, TaxonomyError> {
        self.packages.get(schema_ref).ok_or(TaxonomyError::UnknownTaxonomy {
            reason: UnknownTaxonomyReason::UnregisteredEntrypoint, resource: None,
        })
    }

    pub fn packages(&self) -> impl Iterator<Item = &LoadedTaxonomy<'a>> {
        self.packages.values()
    }
}

/// SHA-256 of `fpline-xbrl.taxonomy-manifest\0\x01`, followed by the package id,
/// version and entrypoint (each a u64 big-endian byte length then UTF-8 bytes),
/// a u64 resource count, and URI-sorted records of the length-framed URI and its
/// 32 expected SHA-256 bytes. There are no separators or locale-dependent sorts.
/// `package_sha256` itself is excluded. Duplicate URIs are refused.
///
/// This helper prepares manifests; only TaxonomySet::load also verifies actual
/// resource bytes. Production expected hashes must come from reviewed pins.
pub fn package_manifest_sha256(
    package: &PinnedTaxonomyPackage<'_>,
) -> Result<[u8; 32], TaxonomyError> {
    manifest_sha256(package, TaxonomyLimits::default())
}

fn manifest_sha256(
    package: &PinnedTaxonomyPackage<'_>, limits: TaxonomyLimits,
) -> Result<[u8; 32], TaxonomyError> {
    let resources = resource_index(package, limits)?;
    let mut bytes = Vec::new();
    append_manifest(&mut bytes, MANIFEST_DOMAIN, limits.max_metadata_bytes)?;
    for value in [package.package_id, package.version, package.entrypoint] {
        append_frame(&mut bytes, value.as_bytes(), limits.max_metadata_bytes)?;
    }
    append_manifest(&mut bytes, &(resources.len() as u64).to_be_bytes(), limits.max_metadata_bytes)?;
    for index in resources.into_values() {
        let resource = &package.resources[index];
        append_frame(&mut bytes, resource.uri.as_bytes(), limits.max_metadata_bytes)?;
        append_manifest(&mut bytes, &resource.sha256, limits.max_metadata_bytes)?;
    }
    Ok(sha256_bytes(&bytes))
}

fn append_frame(bytes: &mut Vec<u8>, value: &[u8], limit: usize) -> Result<(), TaxonomyError> {
    append_manifest(bytes, &(value.len() as u64).to_be_bytes(), limit)?;
    append_manifest(bytes, value, limit)
}

fn append_manifest(bytes: &mut Vec<u8>, value: &[u8], limit: usize) -> Result<(), TaxonomyError> {
    let len = bytes.len().checked_add(value.len())
        .ok_or(TaxonomyError::ResourceLimit(TaxonomyResource::MetadataBytes))?;
    if len > limit { return Err(TaxonomyError::ResourceLimit(TaxonomyResource::MetadataBytes)); }
    bytes.try_reserve(value.len())
        .map_err(|_| TaxonomyError::ResourceLimit(TaxonomyResource::Allocation))?;
    bytes.extend_from_slice(value);
    Ok(())
}

fn resource_index<'a>(
    package: &PinnedTaxonomyPackage<'a>, limits: TaxonomyLimits,
) -> Result<BTreeMap<&'a str, usize>, TaxonomyError> {
    for value in [package.package_id, package.version, package.entrypoint] {
        if value.is_empty() || value.len() > limits.max_uri_bytes || value.len() > URI_HARD_LIMIT {
            return Err(TaxonomyError::InvalidPackage { resource: None, detail: "empty or oversized package identity" });
        }
    }
    if package.resources.len() > limits.max_resources {
        return Err(TaxonomyError::ResourceLimit(TaxonomyResource::Resources));
    }
    let mut resources = BTreeMap::new();
    for (index, resource) in package.resources.iter().enumerate() {
        check_uri_size(resource.uri, limits)?;
        let uri = UriParts::parse(resource.uri)?;
        if resource.uri.is_empty() || uri.fragment.is_some() {
            return Err(TaxonomyError::InvalidPackage { resource: Some(index), detail: "resource URI must identify a document" });
        }
        if remove_dot_segments(uri.path) != uri.path {
            return Err(TaxonomyError::InvalidPackage { resource: Some(index), detail: "resource URI contains dot segments" });
        }
        if resources.insert(resource.uri, index).is_some() {
            return Err(TaxonomyError::InvalidPackage { resource: Some(index), detail: "duplicate resource URI" });
        }
    }
    if !resources.contains_key(package.entrypoint) {
        return Err(TaxonomyError::UnknownTaxonomy {
            reason: UnknownTaxonomyReason::MissingDeclaredEntrypoint, resource: None,
        });
    }
    Ok(resources)
}

struct TaxonomyParseAccounting {
    limits: TaxonomyLimits,
    resources: usize,
    bytes: usize,
    dependencies: usize,
    concepts: usize,
    visits: usize,
    metadata: usize,
}

impl TaxonomyParseAccounting {
    fn new(limits: TaxonomyLimits) -> Self {
        Self { limits, resources: 0, bytes: 0, dependencies: 0, concepts: 0, visits: 0, metadata: 0 }
    }
    fn metadata(&mut self, bytes: usize) -> Result<(), TaxonomyError> {
        increment(&mut self.metadata, bytes, self.limits.max_metadata_bytes, TaxonomyResource::MetadataBytes)
    }
    fn string(&mut self, value: &str) -> Result<String, TaxonomyError> {
        self.metadata(value.len().checked_add(std::mem::size_of::<String>())
            .ok_or(TaxonomyError::ResourceLimit(TaxonomyResource::MetadataBytes))?)?;
        let mut result = String::new();
        result.try_reserve_exact(value.len())
            .map_err(|_| TaxonomyError::ResourceLimit(TaxonomyResource::Allocation))?;
        result.push_str(value);
        Ok(result)
    }
    fn optional_string(&mut self, value: Option<&str>) -> Result<Option<String>, TaxonomyError> {
        value.map(|text| self.string(text)).transpose()
    }
    fn name(&mut self, name: &ExpandedName) -> Result<ExpandedName, TaxonomyError> {
        Ok(ExpandedName { namespace: self.string(&name.namespace)?, local: self.string(&name.local)? })
    }
}

fn increment(value: &mut usize, amount: usize, limit: usize, resource: TaxonomyResource) -> Result<(), TaxonomyError> {
    *value = value.checked_add(amount).filter(|next| *next <= limit)
        .ok_or(TaxonomyError::ResourceLimit(resource))?;
    Ok(())
}

struct Summary {
    kind: TaxonomyDocumentKind,
    namespace: Option<String>,
    concepts: Vec<ConceptDeclaration>,
    references: Vec<Reference>,
    ids: BTreeMap<String, FragmentTarget>,
    linkbases: Vec<LinkbaseSection>,
    effective_namespaces: BTreeSet<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct FragmentTarget {
    name: ExpandedName,
    is_global_element: bool,
    is_role_declaration: bool,
    role_uri: Option<String>,
}

struct Reference {
    target: usize,
    import_namespace: Option<String>,
    role_uri: Option<String>,
    edge: TaxonomyDependency,
}

struct Visit {
    resource: usize,
    requirement: Requirement,
    source: usize,
    offset: usize,
}

enum Requirement {
    Schema,
    Import(Option<String>),
    Include(String),
    Any,
}

fn load_package<'a>(
    package: &PinnedTaxonomyPackage<'a>, budget: &mut TaxonomyParseAccounting,
) -> Result<LoadedTaxonomy<'a>, TaxonomyError> {
    let resources = resource_index(package, budget.limits)?;
    increment(&mut budget.resources, resources.len(), budget.limits.max_resources, TaxonomyResource::Resources)?;
    if manifest_sha256(package, budget.limits)? != package.package_sha256 {
        return Err(TaxonomyError::UnknownTaxonomy {
            reason: UnknownTaxonomyReason::PackageManifestDigest, resource: None,
        });
    }
    let mut pins = Vec::new();
    for &index in resources.values() {
        let resource = &package.resources[index];
        if resource.bytes.len() > budget.limits.max_resource_bytes {
            return Err(TaxonomyError::ResourceLimit(TaxonomyResource::ResourceBytes));
        }
        increment(&mut budget.bytes, resource.bytes.len(), budget.limits.max_total_bytes, TaxonomyResource::TotalBytes)?;
        if sha256_bytes(resource.bytes) != resource.sha256 {
            return Err(TaxonomyError::UnknownTaxonomy {
                reason: UnknownTaxonomyReason::ResourceDigest, resource: Some(index),
            });
        }
        budget.metadata(std::mem::size_of::<ResourcePin<'_>>())?;
        pins.push(ResourcePin { uri: budget.string(resource.uri)?, sha256: resource.sha256, bytes: resource.bytes });
    }
    let entry = resources.get(package.entrypoint).copied().ok_or(TaxonomyError::UnknownTaxonomy {
        reason: UnknownTaxonomyReason::MissingDeclaredEntrypoint, resource: None,
    })?;
    let mut summaries: Vec<Option<Summary>> = (0..package.resources.len()).map(|_| None).collect();
    let mut concepts = BTreeMap::new();
    let mut visited = BTreeSet::new();
    let mut pending = VecDeque::new();
    schedule(&mut pending, Visit { resource: entry, requirement: Requirement::Schema, source: entry, offset: 0 }, budget)?;
    while let Some(visit) = pending.pop_front() {
        let index = visit.resource;
        if summaries[index].is_none() {
            summaries[index] = Some(summarize(index, package, &resources, budget)?);
        }
        let summary = summaries[index].as_mut().ok_or(TaxonomyError::InvalidPackage {
            resource: Some(index), detail: "resource summary absent",
        })?;
        // A locator can discover a chameleon document before an include does.
        // Its document URI alone cannot choose an effective target namespace.
        // Leave it parsed, then instantiate it only through an explicit schema
        // discovery edge. A still-unbound document is refused after traversal.
        if matches!(&visit.requirement, Requirement::Any)
            && summary.kind == TaxonomyDocumentKind::Schema && summary.namespace.is_none() {
            continue;
        }
        let namespace = effective_namespace(summary, &visit)?;
        let key = (index, budget.string(&namespace)?);
        if !visited.insert(key) { continue; }
        summary.effective_namespaces.insert(budget.string(&namespace)?);
        for declaration in &summary.concepts {
            increment(&mut budget.concepts, 1, budget.limits.max_concepts, TaxonomyResource::Concepts)?;
            let mut concept = clone_concept(declaration, budget)?;
            concept.name.namespace = budget.string(&namespace)?;
            // XML Schema chameleon includes adopt absent-namespace component references.
            if summary.namespace.is_none() && !namespace.is_empty() {
                for name in [&mut concept.type_name, &mut concept.substitution_group].into_iter().flatten() {
                    if name.namespace.is_empty() { name.namespace = budget.string(&namespace)?; }
                }
            }
            let key = budget.name(&concept.name)?;
            if concepts.insert(key, concept).is_some() {
                return Err(TaxonomyError::DuplicateConcept { resource: index, offset: declaration.range.start });
            }
        }
        for reference in &summary.references {
            let requirement = match reference.edge.kind {
                DependencyKind::Import => {
                    if reference.import_namespace.as_deref().unwrap_or("") == namespace {
                        return Err(TaxonomyError::NamespaceMismatch { resource: index, offset: reference.edge.offset });
                    }
                    Requirement::Import(budget.optional_string(reference.import_namespace.as_deref())?)
                }
                DependencyKind::Include => Requirement::Include(budget.string(&namespace)?),
                DependencyKind::SchemaRef => Requirement::Schema,
                _ => Requirement::Any,
            };
            // Fragment-only references to this document do not create a new
            // chameleon namespace context; their targets are checked below.
            if reference.target == index && matches!(&requirement, Requirement::Any) { continue; }
            schedule(&mut pending, Visit {
                resource: reference.target, requirement, source: index, offset: reference.edge.offset,
            }, budget)?;
        }
    }
    for (resource, summary) in summaries.iter().enumerate() {
        if summary.as_ref().is_some_and(|summary| summary.kind == TaxonomyDocumentKind::Schema
            && summary.effective_namespaces.is_empty()) {
            return Err(TaxonomyError::UnsupportedSchema {
                resource, offset: 0, detail: "namespace-less schema discovered without an explicit schema context",
            });
        }
    }
    validate_reference_targets(&summaries)?;
    let mut documents = Vec::new();
    let mut dependencies = Vec::new();
    for &index in resources.values() {
        let Some(summary) = summaries[index].take() else { continue; };
        let resource = &package.resources[index];
        budget.metadata(std::mem::size_of::<TaxonomyDocument<'_>>())?;
        documents.push(TaxonomyDocument {
            uri: budget.string(resource.uri)?, bytes: resource.bytes, sha256: resource.sha256,
            kind: summary.kind, target_namespace: summary.namespace,
            effective_namespaces: summary.effective_namespaces.into_iter().collect(),
            linkbases: summary.linkbases,
            fragments: summary.ids,
        });
        for reference in summary.references { dependencies.push(reference.edge); }
    }
    Ok(LoadedTaxonomy {
        package_id: budget.string(package.package_id)?, version: budget.string(package.version)?,
        entrypoint: budget.string(package.entrypoint)?, package_sha256: package.package_sha256,
        entrypoint_sha256: package.resources[entry].sha256,
        pins, resources: documents, dependencies, concepts,
    })
}

fn schedule(pending: &mut VecDeque<Visit>, visit: Visit, budget: &mut TaxonomyParseAccounting) -> Result<(), TaxonomyError> {
    increment(&mut budget.visits, 1, budget.limits.max_graph_visits, TaxonomyResource::GraphVisits)?;
    budget.metadata(std::mem::size_of::<Visit>())?;
    pending.try_reserve(1).map_err(|_| TaxonomyError::ResourceLimit(TaxonomyResource::Allocation))?;
    pending.push_back(visit);
    Ok(())
}

fn effective_namespace(summary: &Summary, visit: &Visit) -> Result<String, TaxonomyError> {
    let actual = summary.namespace.as_deref().unwrap_or("");
    let mismatch = || TaxonomyError::NamespaceMismatch { resource: visit.source, offset: visit.offset };
    match &visit.requirement {
        Requirement::Any => Ok(actual.to_owned()),
        Requirement::Schema if summary.kind == TaxonomyDocumentKind::Schema => Ok(actual.to_owned()),
        Requirement::Import(expected) if summary.kind == TaxonomyDocumentKind::Schema => {
            if expected.as_deref().unwrap_or("") != actual { return Err(mismatch()); }
            Ok(actual.to_owned())
        }
        Requirement::Include(expected) if summary.kind == TaxonomyDocumentKind::Schema => {
            if summary.namespace.is_some() && actual != expected { return Err(mismatch()); }
            Ok(expected.clone())
        }
        _ => Err(mismatch()),
    }
}

fn clone_concept(value: &ConceptDeclaration, budget: &mut TaxonomyParseAccounting) -> Result<ConceptDeclaration, TaxonomyError> {
    budget.metadata(std::mem::size_of::<ConceptDeclaration>())?;
    Ok(ConceptDeclaration {
        name: budget.name(&value.name)?,
        type_name: value.type_name.as_ref().map(|name| budget.name(name)).transpose()?,
        substitution_group: value.substitution_group.as_ref().map(|name| budget.name(name)).transpose()?,
        period_type: value.period_type, balance: value.balance,
        abstract_: value.abstract_, nillable: value.nillable,
        id: budget.optional_string(value.id.as_deref())?,
        typed_domain_ref: budget.optional_string(value.typed_domain_ref.as_deref())?,
        source_uri: budget.string(&value.source_uri)?, element_path: budget.string(&value.element_path)?,
        range: value.range.clone(),
    })
}

fn summarize(
    resource: usize, package: &PinnedTaxonomyPackage<'_>, resources: &BTreeMap<&str, usize>, budget: &mut TaxonomyParseAccounting,
) -> Result<Summary, TaxonomyError> {
    let input = &package.resources[resource];
    let doc = parse_xml(input.bytes, budget.limits.xml)
        .map_err(|error| TaxonomyError::MalformedXml { resource, error })?;
    let root = get_node(&doc, doc.root(), resource)?;
    let kind = if is(root, XS, "schema") { TaxonomyDocumentKind::Schema }
        else if is(root, LINK, "linkbase") { TaxonomyDocumentKind::Linkbase }
        else { return Err(TaxonomyError::InvalidSchema { resource, offset: root.range.start, detail: "expected schema or linkbase root" }); };
    let namespace = match attribute(root, "", "targetNamespace") {
        Some("") => return Err(TaxonomyError::InvalidSchema { resource, offset: root.range.start, detail: "empty targetNamespace" }),
        Some(value) if kind == TaxonomyDocumentKind::Schema => Some(budget.string(value)?),
        _ => None,
    };
    let mut summary = Summary {
        kind, namespace, concepts: Vec::new(), references: Vec::new(), ids: BTreeMap::new(),
        linkbases: Vec::new(), effective_namespaces: BTreeSet::new(),
    };
    // Active link content begins only at schema annotation/appinfo or the
    // linkbase root, never inside documentation that merely quotes an example.
    let mut active_links = BTreeSet::new();
    if kind == TaxonomyDocumentKind::Linkbase { active_links.insert(doc.root()); }
    for (index, node) in doc.nodes().iter().enumerate() {
        let global = node.parent == Some(doc.root()) && is(node, XS, "element") && kind == TaxonomyDocumentKind::Schema;
        let is_role_declaration = (is(node, LINK, "roleType") || is(node, LINK, "arcroleType"))
            && node.parent.map(|parent| is_schema_appinfo(&doc, parent, resource)).transpose()?.unwrap_or(false);
        let role_attribute = if is(node, LINK, "roleType") { attribute(node, "", "roleURI") }
            else if is(node, LINK, "arcroleType") { attribute(node, "", "arcroleURI") } else { None };
        for id in [attribute(node, "", "id"), attribute(node, XML, "id")].into_iter().flatten() {
            if !is_ncname(id) || summary.ids.contains_key(id) {
                return Err(TaxonomyError::InvalidSchema { resource, offset: node.range.start, detail: "invalid or duplicate XML id" });
            }
            budget.metadata(std::mem::size_of::<FragmentTarget>())?;
            summary.ids.insert(budget.string(id)?, FragmentTarget {
                name: budget.name(&node.name)?, is_global_element: global,
                is_role_declaration, role_uri: budget.optional_string(role_attribute)?,
            });
        }
        let appinfo = is_schema_appinfo(&doc, index, resource)?;
        let inherited_link = node.parent.is_some_and(|parent| active_links.contains(&parent));
        if appinfo || inherited_link { active_links.insert(index); }
        let link_content = inherited_link || (kind == TaxonomyDocumentKind::Linkbase && index == doc.root());
        let inline_link = link_content && (is(node, LINK, "linkbase") || attribute(node, XLINK, "type") == Some("extended"));
        if inline_link {
            budget.metadata(std::mem::size_of::<LinkbaseSection>())?;
            summary.linkbases.push(LinkbaseSection {
                range: node.range.clone(), element_path: path(&doc, index, resource, budget)?,
                role: budget.optional_string(attribute(node, XLINK, "role"))?,
            });
        }
        if node.parent == Some(doc.root()) && kind == TaxonomyDocumentKind::Schema {
            let dependency = if is(node, XS, "import") { Some(DependencyKind::Import) }
                else if is(node, XS, "include") { Some(DependencyKind::Include) }
                else { None };
            if is(node, XS, "redefine") || is(node, XS, "override") {
                return Err(TaxonomyError::UnsupportedSchema { resource, offset: node.range.start, detail: "schema redefine/override requires component replacement semantics" });
            }
            if let Some(dependency) = dependency {
                let href = attribute(node, "", "schemaLocation").ok_or(TaxonomyError::UnsupportedSchema {
                    resource, offset: node.range.start, detail: "namespace-only imports have no pinned document location",
                })?;
                let import_namespace = if dependency == DependencyKind::Import {
                    budget.optional_string(attribute(node, "", "namespace"))?
                } else { None };
                add_reference(&doc, index, resource, package, resources, dependency, href, import_namespace, &mut summary, budget)?;
            }
            if global {
                let concept = read_concept(&doc, index, resource, input.uri, summary.namespace.as_deref(), budget)?;
                if let Some(href) = attribute(node, XBRLDT, "typedDomainRef") {
                    add_reference(&doc, index, resource, package, resources, DependencyKind::TypedDomainRef, href, None, &mut summary, budget)?;
                }
                summary.concepts.push(concept);
            }
        }
        if !link_content { continue; }
        let dependency = if is(node, LINK, "linkbaseRef") { Some(DependencyKind::LinkbaseRef) }
            else if is(node, LINK, "schemaRef") { Some(DependencyKind::SchemaRef) }
            else if is(node, LINK, "roleRef") { Some(DependencyKind::RoleRef) }
            else if is(node, LINK, "arcroleRef") { Some(DependencyKind::ArcroleRef) }
            else if is(node, LINK, "loc") || attribute(node, XLINK, "type") == Some("locator") { Some(DependencyKind::Locator) }
            else { None };
        if let Some(dependency) = dependency {
            if dependency == DependencyKind::Locator && attribute(node, XLINK, "type") != Some("locator") {
                return Err(TaxonomyError::InvalidLinkbase { resource, offset: node.range.start, detail: "locator must have xlink:type locator" });
            }
            if dependency != DependencyKind::Locator && attribute(node, XLINK, "type") != Some("simple") {
                return Err(TaxonomyError::InvalidLinkbase { resource, offset: node.range.start, detail: "reference must have xlink:type simple" });
            }
            let href = attribute(node, XLINK, "href").ok_or(TaxonomyError::InvalidLinkbase {
                resource, offset: node.range.start, detail: "missing reference href",
            })?;
            add_reference(&doc, index, resource, package, resources, dependency, href, None, &mut summary, budget)?;
        }
    }
    Ok(summary)
}

fn is(node: &XmlNode, namespace: &str, local: &str) -> bool {
    node.name.namespace == namespace && node.name.local == local
}

fn attribute<'a>(node: &'a XmlNode, namespace: &str, local: &str) -> Option<&'a str> {
    node.attribute(namespace, local).map(|value| value.value.as_str())
}

fn get_node<'d, 'a>(doc: &'d XmlDocument<'a>, index: usize, resource: usize) -> Result<&'d XmlNode, TaxonomyError> {
    doc.node(index).ok_or(TaxonomyError::InvalidSchema { resource, offset: 0, detail: "invalid XML node coordinate" })
}

fn is_schema_appinfo(doc: &XmlDocument<'_>, index: usize, resource: usize) -> Result<bool, TaxonomyError> {
    let node = get_node(doc, index, resource)?;
    if !is(node, XS, "appinfo") { return Ok(false); }
    let Some(parent) = node.parent else { return Ok(false); };
    let annotation = get_node(doc, parent, resource)?;
    Ok(is(annotation, XS, "annotation") && annotation.parent == Some(doc.root())
        && is(get_node(doc, doc.root(), resource)?, XS, "schema"))
}

fn path(doc: &XmlDocument<'_>, index: usize, resource: usize, budget: &mut TaxonomyParseAccounting) -> Result<String, TaxonomyError> {
    let value = doc.element_path(index).ok_or(TaxonomyError::InvalidSchema {
        resource, offset: 0, detail: "invalid XML element path",
    })?;
    budget.metadata(value.len() + std::mem::size_of::<String>())?;
    Ok(value)
}

fn read_concept(
    doc: &XmlDocument<'_>, index: usize, resource: usize, uri: &str,
    namespace: Option<&str>, budget: &mut TaxonomyParseAccounting,
) -> Result<ConceptDeclaration, TaxonomyError> {
    let node = get_node(doc, index, resource)?;
    let invalid = |detail| TaxonomyError::InvalidSchema { resource, offset: node.range.start, detail };
    let name = attribute(node, "", "name").ok_or_else(|| invalid("global element has no name"))?;
    if !is_ncname(name) { return Err(invalid("global element name is not NCName")); }
    let period_type = match attribute(node, XBRLI, "periodType") {
        Some("instant") => Some(PeriodType::Instant), Some("duration") => Some(PeriodType::Duration),
        None => None, _ => return Err(invalid("invalid periodType")),
    };
    let balance = match attribute(node, XBRLI, "balance") {
        Some("debit") => Some(Balance::Debit), Some("credit") => Some(Balance::Credit),
        None => None, _ => return Err(invalid("invalid balance")),
    };
    budget.metadata(std::mem::size_of::<ConceptDeclaration>())?;
    Ok(ConceptDeclaration {
        name: ExpandedName { namespace: budget.string(namespace.unwrap_or(""))?, local: budget.string(name)? },
        type_name: qname_attribute(node, "type", resource, budget)?,
        substitution_group: qname_attribute(node, "substitutionGroup", resource, budget)?,
        period_type, balance,
        abstract_: boolean_attribute(node, "abstract", resource)?,
        nillable: boolean_attribute(node, "nillable", resource)?,
        id: budget.optional_string(attribute(node, "", "id"))?,
        typed_domain_ref: budget.optional_string(attribute(node, XBRLDT, "typedDomainRef"))?,
        source_uri: budget.string(uri)?, element_path: path(doc, index, resource, budget)?, range: node.range.clone(),
    })
}

fn qname_attribute(node: &XmlNode, name: &str, resource: usize, budget: &mut TaxonomyParseAccounting) -> Result<Option<ExpandedName>, TaxonomyError> {
    let Some(value) = attribute(node, "", name) else { return Ok(None); };
    let resolved = node.resolve_qname(value.trim_matches([' ', '\t', '\n', '\r']))
        .map_err(|error| TaxonomyError::MalformedXml { resource, error })?;
    budget.metadata(resolved.namespace.len() + resolved.local.len() + std::mem::size_of::<ExpandedName>())?;
    Ok(Some(resolved))
}

fn boolean_attribute(node: &XmlNode, name: &str, resource: usize) -> Result<bool, TaxonomyError> {
    match attribute(node, "", name).map(|text| text.trim_matches([' ', '\t', '\n', '\r'])) {
        None | Some("false" | "0") => Ok(false), Some("true" | "1") => Ok(true),
        _ => Err(TaxonomyError::InvalidSchema { resource, offset: node.range.start, detail: "invalid schema boolean" }),
    }
}

#[allow(clippy::too_many_arguments)]
fn add_reference(
    doc: &XmlDocument<'_>, index: usize, resource: usize, package: &PinnedTaxonomyPackage<'_>,
    resources: &BTreeMap<&str, usize>, kind: DependencyKind, href: &str, import_namespace: Option<String>,
    summary: &mut Summary, budget: &mut TaxonomyParseAccounting,
) -> Result<(), TaxonomyError> {
    let node = get_node(doc, index, resource)?;
    if href.is_empty() {
        return Err(TaxonomyError::InvalidLinkbase { resource, offset: node.range.start, detail: "empty dependency reference" });
    }
    check_uri_size(href, budget.limits)?;
    increment(&mut budget.dependencies, 1, budget.limits.max_dependencies, TaxonomyResource::Dependencies)?;
    let base = element_base(doc, index, package.resources[resource].uri, resource, budget.limits)?;
    let resolved = resolve_uri(&base, href)?;
    check_uri_size(&resolved, budget.limits)?;
    let (target_uri, fragment) = match resolved.split_once('#') {
        Some((uri, fragment)) => (uri, Some(fragment)), None => (resolved.as_str(), None),
    };
    let target = resources.get(target_uri).copied().ok_or(TaxonomyError::MissingResource { resource, offset: node.range.start })?;
    budget.metadata(std::mem::size_of::<Reference>())?;
    summary.references.push(Reference {
        target, import_namespace,
        role_uri: budget.optional_string(match kind {
            DependencyKind::RoleRef => attribute(node, "", "roleURI"),
            DependencyKind::ArcroleRef => attribute(node, "", "arcroleURI"),
            _ => None,
        })?,
        edge: TaxonomyDependency {
            source_uri: budget.string(package.resources[resource].uri)?, target_uri: budget.string(target_uri)?,
            kind, reference: budget.string(href)?, fragment: budget.optional_string(fragment)?,
            element_path: path(doc, index, resource, budget)?, offset: node.range.start,
        },
    });
    Ok(())
}

fn element_base(
    doc: &XmlDocument<'_>, index: usize, document_uri: &str, resource: usize, limits: TaxonomyLimits,
) -> Result<String, TaxonomyError> {
    let mut chain = Vec::new();
    let mut current = Some(index);
    while let Some(index) = current {
        if chain.len() > limits.xml.max_depth {
            return Err(TaxonomyError::ResourceLimit(TaxonomyResource::GraphVisits));
        }
        let node = get_node(doc, index, resource)?;
        if let Some(base) = attribute(node, XML, "base") { chain.push(base); }
        current = node.parent;
    }
    let mut base = document_uri.to_owned();
    for reference in chain.into_iter().rev() {
        check_uri_size(reference, limits)?;
        base = resolve_uri(&base, reference)?;
        check_uri_size(&base, limits)?;
        if base.contains('#') {
            return Err(TaxonomyError::InvalidUri { detail: "xml:base must not contain a fragment" });
        }
    }
    Ok(base)
}

fn validate_reference_targets(summaries: &[Option<Summary>]) -> Result<(), TaxonomyError> {
    for (resource, source) in summaries.iter().enumerate() {
        let Some(source) = source else { continue; };
        for reference in &source.references {
            let invalid = |detail| TaxonomyError::InvalidLinkbase { resource, offset: reference.edge.offset, detail };
            let target = summaries.get(reference.target).and_then(Option::as_ref)
                .ok_or_else(|| invalid("dependency was not discovered"))?;
            validate_target(reference.edge.kind, reference.edge.fragment.as_deref(), target.kind,
                &target.ids, reference.role_uri.as_deref(), resource, reference.edge.offset)?;
        }
    }
    Ok(())
}

fn validate_target(
    kind: DependencyKind, fragment: Option<&str>, document_kind: TaxonomyDocumentKind,
    ids: &BTreeMap<String, FragmentTarget>, role_uri: Option<&str>, resource: usize, offset: usize,
) -> Result<(), TaxonomyError> {
    let invalid = |detail| TaxonomyError::InvalidLinkbase { resource, offset, detail };
    let anchor = if let Some(fragment) = fragment.filter(|value| !value.is_empty()) {
        if !is_ncname(fragment) { return Err(invalid("only shorthand XML-id fragments are supported")); }
        Some(ids.get(fragment).ok_or_else(|| invalid("fragment id is absent in pinned document"))?)
    } else { None };
    match kind {
        DependencyKind::LinkbaseRef => {
            if let Some(anchor) = anchor {
                if anchor.name.namespace != LINK || anchor.name.local != "linkbase" {
                    return Err(invalid("linkbaseRef fragment is not a linkbase"));
                }
            } else if document_kind != TaxonomyDocumentKind::Linkbase {
                return Err(invalid("linkbaseRef does not identify a linkbase"));
            }
        }
        DependencyKind::RoleRef | DependencyKind::ArcroleRef => {
            let local = if kind == DependencyKind::RoleRef { "roleType" } else { "arcroleType" };
            let anchor = anchor.filter(|anchor| document_kind == TaxonomyDocumentKind::Schema
                && anchor.name.namespace == LINK && anchor.name.local == local && anchor.is_role_declaration)
                .ok_or_else(|| invalid("role reference does not identify its declaration"))?;
            let expected = role_uri.map(|value| value.trim_matches([' ', '\t', '\r', '\n']))
                .filter(|value| !value.is_empty()).ok_or_else(|| invalid("role reference has no role URI"))?;
            let declared = anchor.role_uri.as_deref().map(|value| value.trim_matches([' ', '\t', '\r', '\n']))
                .filter(|value| !value.is_empty()).ok_or_else(|| invalid("role declaration has no role URI"))?;
            UriParts::parse(expected)?;
            UriParts::parse(declared)?;
            if expected != declared { return Err(invalid("role reference URI disagrees with its declaration")); }
        }
        DependencyKind::TypedDomainRef => {
            if !anchor.is_some_and(|anchor| anchor.is_global_element) {
                return Err(invalid("typedDomainRef does not identify a global element"));
            }
        }
        DependencyKind::Locator if anchor.is_none() => return Err(invalid("locator has no XML-id target")),
        DependencyKind::Import | DependencyKind::Include | DependencyKind::SchemaRef => {
            if document_kind != TaxonomyDocumentKind::Schema
                || anchor.is_some_and(|anchor| anchor.name.namespace != XS || anchor.name.local != "schema") {
                return Err(invalid("schema reference does not identify a schema"));
            }
        }
        _ => {}
    }
    Ok(())
}

fn check_uri_size(value: &str, limits: TaxonomyLimits) -> Result<(), TaxonomyError> {
    if value.len() > limits.max_uri_bytes || value.len() > URI_HARD_LIMIT {
        Err(TaxonomyError::ResourceLimit(TaxonomyResource::UriBytes))
    } else { Ok(()) }
}

#[derive(Clone, Copy)]
struct UriParts<'a> {
    scheme: Option<&'a str>, authority: Option<&'a str>, path: &'a str,
    query: Option<&'a str>, fragment: Option<&'a str>,
}

impl<'a> UriParts<'a> {
    fn parse(value: &'a str) -> Result<Self, TaxonomyError> {
        if value.len() > URI_HARD_LIMIT {
            return Err(TaxonomyError::ResourceLimit(TaxonomyResource::UriBytes));
        }
        let invalid = || TaxonomyError::InvalidUri { detail: "invalid URI-reference syntax" };
        let bytes = value.as_bytes();
        for (index, &byte) in bytes.iter().enumerate() {
            if !(byte.is_ascii_alphanumeric() || b"-._~:/?#[]@!$&'()*+,;=%".contains(&byte)) { return Err(invalid()); }
            if byte == b'%' && !(bytes.get(index + 1).is_some_and(u8::is_ascii_hexdigit)
                && bytes.get(index + 2).is_some_and(u8::is_ascii_hexdigit)) { return Err(invalid()); }
        }
        let (rest, fragment) = match value.split_once('#') {
            Some((rest, fragment)) if !fragment.contains('#') => (rest, Some(fragment)),
            Some(_) => return Err(invalid()), None => (value, None),
        };
        let (rest, query) = match rest.split_once('?') { Some((rest, query)) => (rest, Some(query)), None => (rest, None) };
        let colon = rest.find(':').filter(|&colon| rest.find('/').is_none_or(|slash| colon < slash));
        let (scheme, rest) = if let Some(colon) = colon {
            let scheme = &rest[..colon];
            if !scheme.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
                || !scheme.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b)) { return Err(invalid()); }
            (Some(scheme), &rest[colon + 1..])
        } else { (None, rest) };
        let (authority, path) = if let Some(rest) = rest.strip_prefix("//") {
            let end = rest.find('/').unwrap_or(rest.len());
            (Some(&rest[..end]), &rest[end..])
        } else { (None, rest) };
        if !path.bytes().all(|byte| pchar(byte) || byte == b'/')
            || query.is_some_and(|text| !text.bytes().all(|byte| pchar(byte) || b"/?".contains(&byte)))
            || fragment.is_some_and(|text| !text.bytes().all(|byte| pchar(byte) || b"/?".contains(&byte)))
            || authority.is_some_and(|text| !valid_authority(text)) {
            return Err(invalid());
        }
        Ok(Self { scheme, authority, path, query, fragment })
    }
}

fn unreserved_or_subdelim(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=".contains(&byte)
}

fn pchar(byte: u8) -> bool { unreserved_or_subdelim(byte) || b":@%".contains(&byte) }

fn valid_authority(value: &str) -> bool {
    let host_port = if let Some((userinfo, host_port)) = value.split_once('@') {
        if !userinfo.bytes().all(|byte| unreserved_or_subdelim(byte) || b":%".contains(&byte)) {
            return false;
        }
        host_port
    } else { value };
    if let Some(literal) = host_port.strip_prefix('[') {
        let Some((address, rest)) = literal.split_once(']') else { return false; };
        if !(rest.is_empty() || rest.strip_prefix(':').is_some_and(|port| port.bytes().all(|byte| byte.is_ascii_digit()))) {
            return false;
        }
        if let Some(future) = address.strip_prefix('v').or_else(|| address.strip_prefix('V')) {
            let Some((version, address)) = future.split_once('.') else { return false; };
            return !version.is_empty() && version.bytes().all(|byte| byte.is_ascii_hexdigit())
                && !address.is_empty() && address.bytes().all(|byte| unreserved_or_subdelim(byte) || byte == b':');
        }
        valid_ipv6(address)
    } else {
        let host = if let Some((host, port)) = host_port.rsplit_once(':') {
            if !port.bytes().all(|byte| byte.is_ascii_digit()) { return false; }
            host
        } else { host_port };
        host.bytes().all(|byte| unreserved_or_subdelim(byte) || byte == b'%')
    }
}

fn valid_ipv6(address: &str) -> bool {
    let (left, right, compressed) = if let Some((left, right)) = address.split_once("::") {
        if right.contains("::") { return false; }
        (left, right, true)
    } else { (address, "", false) };
    let mut words = 0usize;
    for (side_index, side) in [left, right].into_iter().enumerate() {
        if side.is_empty() { continue; }
        let mut parts = side.split(':').peekable();
        while let Some(part) = parts.next() {
            if part.contains('.') {
                if parts.peek().is_some() || (compressed && side_index == 0) || !valid_ipv4(part) { return false; }
                words += 2;
            } else {
                if part.is_empty() || part.len() > 4 || !part.bytes().all(|byte| byte.is_ascii_hexdigit()) { return false; }
                words += 1;
            }
        }
    }
    if compressed { words < 8 } else { words == 8 }
}

fn valid_ipv4(address: &str) -> bool {
    let parts: Vec<&str> = address.split('.').collect();
    parts.len() == 4 && parts.into_iter().all(|part| !part.is_empty() && part.len() <= 3
        && (part.len() == 1 || !part.starts_with('0')) && part.bytes().all(|byte| byte.is_ascii_digit())
        && part.parse::<u8>().is_ok())
}

/// RFC 3986 reference resolution, with no percent-decoding, case folding,
/// filesystem access or network access. Relative local document names remain
/// relative; admission and schemaRef lookup still compare the exact result.
pub fn resolve_uri(base: &str, reference: &str) -> Result<String, TaxonomyError> {
    let base = UriParts::parse(base)?;
    let reference = UriParts::parse(reference)?;
    let (scheme, authority, path, query) = if reference.scheme.is_some() {
        (reference.scheme, reference.authority, remove_dot_segments(reference.path), reference.query)
    } else if reference.authority.is_some() {
        (base.scheme, reference.authority, remove_dot_segments(reference.path), reference.query)
    } else if reference.path.is_empty() {
        (base.scheme, base.authority, base.path.to_owned(), reference.query.or(base.query))
    } else {
        let path = if reference.path.starts_with('/') { reference.path.to_owned() }
            else if base.authority.is_some() && base.path.is_empty() { format!("/{}", reference.path) }
            else {
                let prefix = base.path.rfind('/').map_or("", |end| &base.path[..=end]);
                format!("{prefix}{}", reference.path)
            };
        (base.scheme, base.authority, remove_dot_segments(&path), reference.query)
    };
    let mut result = String::new();
    if let Some(scheme) = scheme { result.push_str(scheme); result.push(':'); }
    if let Some(authority) = authority { result.push_str("//"); result.push_str(authority); }
    result.push_str(&path);
    if let Some(query) = query { result.push('?'); result.push_str(query); }
    if let Some(fragment) = reference.fragment { result.push('#'); result.push_str(fragment); }
    if result.len() > URI_HARD_LIMIT {
        return Err(TaxonomyError::ResourceLimit(TaxonomyResource::UriBytes));
    }
    Ok(result)
}

fn remove_dot_segments(mut input: &str) -> String {
    let absolute = input.starts_with('/');
    let mut output = String::new();
    while !input.is_empty() {
        if let Some(rest) = input.strip_prefix("../") { input = rest; }
        else if let Some(rest) = input.strip_prefix("./") { input = rest; }
        else if input.starts_with("/./") { input = &input[2..]; }
        else if input == "/." { input = "/"; }
        else if input.starts_with("/../") || input == "/.." {
            input = if input == "/.." { "/" } else { &input[3..] };
            output.truncate(output.rfind('/').unwrap_or(0));
        } else if input == "." || input == ".." { input = ""; }
        else {
            let start = usize::from(input.starts_with('/'));
            let end = input[start..].find('/').map_or(input.len(), |end| start + end);
            output.push_str(&input[..end]);
            input = &input[end..];
        }
    }
    if !absolute && output.starts_with('/') { output.remove(0); }
    output
}
