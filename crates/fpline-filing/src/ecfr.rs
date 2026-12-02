//! Bounded, source-preserving eCFR versioner XML decoding (BD-063).
//!
//! The primary API contract is
//! <https://www.ecfr.gov/developers/documentation/api/v1.json>. Its full-source
//! route returns either a whole title or processed subsets. This reader covers
//! processed PART (DIV5) and SECTION (DIV8) documents. The latter shape was
//! observed at the documented title-18/part-284/section-284.13 route. The GPO
//! vocabulary and increasing, possibly skipped DIV levels are described in
//! <https://github.com/usgpo/bulk-data/blob/main/ECFR-XML-User-Guide.md>.
//! Whole-title DLPSTEXTCLASS/ECFR renditions are a separate unsupported profile.
//!
//! A caller supplies the expected raw SHA-256 and the title, part and edition
//! from its acquisition admission. Processed XML need not contain the title or
//! edition, so those coordinates are retained assertions, not authenticated
//! publication evidence. A date in a heading, source credit, NODE attribute or
//! hierarchy_metadata never replaces them. No legal authority is minted here.
//!
//! Paragraphs are retained in source order with exact XML and decoded text.
//! The source's flat "(a)", "(1)", "(i)" labels do not prove a nesting path;
//! callers select an exact paragraph ordinal or locator, never a guessed path.
//! Footnotes, tables, images and other source nodes remain in the XML tree.
//! Links, markup and instruction-like text are data and are never followed.

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;

use fpline_time::CivilDate;
use fpline_xbrl::sha256::sha256_bytes;
use fpline_xbrl::xml::{
    XmlContent, XmlDocument, XmlError, XmlErrorKind, XmlLimits, XmlNode, XmlResource, parse_xml,
};

pub const ECFR_PARSER_ID: &str = "fpline-filing.ecfr-versioner";
pub const ECFR_PARSER_VERSION: &str = "1";

/// Coordinates supplied by the source owner, not inferred from document text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EcfrSource {
    pub title: u16,
    pub part: String,
    pub edition: CivilDate,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EcfrLimits {
    pub xml: XmlLimits,
    pub max_divisions: usize,
    pub max_sections: usize,
    pub max_paragraphs: usize,
    pub max_identity_bytes: usize,
    pub max_text_bytes: usize,
    /// Cumulative copied text, identity strings and element paths.
    pub max_retained_bytes: usize,
}

impl Default for EcfrLimits {
    fn default() -> Self {
        Self {
            xml: XmlLimits::default(),
            max_divisions: 100_000,
            max_sections: 50_000,
            max_paragraphs: 250_000,
            max_identity_bytes: 512,
            max_text_bytes: 2 * 1024 * 1024,
            max_retained_bytes: 64 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EcfrResource {
    Divisions,
    Sections,
    Paragraphs,
    IdentityBytes,
    TextBytes,
    RetainedBytes,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EcfrErrorKind {
    Xml(XmlErrorKind),
    DigestMismatch,
    UnsupportedDocument,
    SchemaDrift,
    InvalidSource,
    SourceScopeMismatch,
    InvalidSelector,
    MissingSection,
    AmbiguousSection,
    ResourceLimit(EcfrResource),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EcfrError {
    pub kind: EcfrErrorKind,
    pub offset: usize,
    pub detail: &'static str,
}

impl EcfrError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self.kind {
            EcfrErrorKind::SchemaDrift
            | EcfrErrorKind::UnsupportedDocument
            | EcfrErrorKind::SourceScopeMismatch => Some(242),
            EcfrErrorKind::DigestMismatch => Some(247),
            EcfrErrorKind::MissingSection => Some(270),
            EcfrErrorKind::AmbiguousSection => Some(207),
            _ => None,
        }
    }
}

impl fmt::Display for EcfrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} at byte {}: {}", self.kind, self.offset, self.detail)
    }
}
impl std::error::Error for EcfrError {}
impl From<XmlError> for EcfrError {
    fn from(value: XmlError) -> Self {
        Self { kind: EcfrErrorKind::Xml(value.kind), offset: value.offset, detail: value.detail }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EcfrDivisionKind {
    Part,
    Subpart,
    SubjectGroup,
    Section,
    Appendix,
}

impl EcfrDivisionKind {
    const fn level(self) -> u8 {
        match self {
            Self::Part => 5,
            Self::Subpart => 6,
            Self::SubjectGroup => 7,
            Self::Section => 8,
            Self::Appendix => 9,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EcfrLocator {
    pub source_sha256: [u8; 32],
    pub element_path: String,
    pub element_range: Range<usize>,
    pub content_range: Range<usize>,
    node_index: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EcfrDivision {
    kind: EcfrDivisionKind,
    /// XML-decoded N attribute, including any section sign or whitespace.
    number: String,
    parent: Option<usize>,
    locator: EcfrLocator,
}

impl EcfrDivision {
    pub const fn kind(&self) -> EcfrDivisionKind { self.kind }
    pub fn number(&self) -> &str { &self.number }
    /// Index in the owning document's divisions, not a source NODE identifier.
    pub const fn parent(&self) -> Option<usize> { self.parent }
    pub fn locator(&self) -> &EcfrLocator { &self.locator }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EcfrText {
    text: String,
    raw_sha256: [u8; 32],
    text_sha256: [u8; 32],
    locator: EcfrLocator,
}

impl EcfrText {
    /// XML-decoded descendant text in source order. No whitespace collapse,
    /// case folding, punctuation rewrite or paragraph-label interpretation.
    pub fn text(&self) -> &str { &self.text }
    /// Digest of the complete original element, including its markup.
    pub const fn raw_sha256(&self) -> [u8; 32] { self.raw_sha256 }
    pub const fn text_sha256(&self) -> [u8; 32] { self.text_sha256 }
    pub fn locator(&self) -> &EcfrLocator { &self.locator }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EcfrSection {
    number: String,
    division: usize,
    heading: Option<EcfrText>,
    paragraphs: Vec<EcfrText>,
}

impl EcfrSection {
    /// Exact section designation without the optional source section sign.
    pub fn number(&self) -> &str { &self.number }
    pub const fn division(&self) -> usize { self.division }
    pub fn heading(&self) -> Option<&EcfrText> { self.heading.as_ref() }
    pub fn paragraphs(&self) -> &[EcfrText] { &self.paragraphs }
    /// One-based source occurrence. This does not infer a legal paragraph path.
    pub fn paragraph(&self, ordinal: usize) -> Option<&EcfrText> {
        ordinal.checked_sub(1).and_then(|index| self.paragraphs.get(index))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EcfrDocument<'a> {
    xml: XmlDocument<'a>,
    source: EcfrSource,
    source_sha256: [u8; 32],
    divisions: Vec<EcfrDivision>,
    sections: Vec<EcfrSection>,
    section_index: BTreeMap<String, Vec<usize>>,
}

impl<'a> EcfrDocument<'a> {
    pub fn xml(&self) -> &XmlDocument<'a> { &self.xml }
    pub fn source(&self) -> &'a str { self.xml.source() }
    pub fn identity(&self) -> &EcfrSource { &self.source }
    pub const fn source_sha256(&self) -> [u8; 32] { self.source_sha256 }
    pub fn divisions(&self) -> &[EcfrDivision] { &self.divisions }
    pub fn sections(&self) -> &[EcfrSection] { &self.sections }

    /// Both identical and conflicting duplicate section numbers refuse use.
    /// Every occurrence remains available in sections at its original locator.
    pub fn section(&self, number: &str) -> Result<&EcfrSection, EcfrError> {
        if !valid_section(number, &self.source.part) {
            return Err(error(EcfrErrorKind::InvalidSelector, 0, "invalid exact section selector"));
        }
        let matches = self.section_index.get(number)
            .ok_or_else(|| error(EcfrErrorKind::MissingSection, 0, "section is absent from these bytes"))?;
        if matches.len() != 1 {
            return Err(error(EcfrErrorKind::AmbiguousSection, 0, "multiple source sections share this designation"));
        }
        Ok(&self.sections[matches[0]])
    }

    pub fn raw_element(&self, locator: &EcfrLocator) -> Option<&'a str> {
        self.valid_locator(locator).then(|| self.xml.raw(&locator.element_range)).flatten()
    }

    pub fn raw_content(&self, locator: &EcfrLocator) -> Option<&'a str> {
        self.valid_locator(locator).then(|| self.xml.raw(&locator.content_range)).flatten()
    }

    fn valid_locator(&self, locator: &EcfrLocator) -> bool {
        locator.source_sha256 == self.source_sha256
            && self.xml.node(locator.node_index).is_some_and(|node| {
                node.range == locator.element_range && node.inner_range == locator.content_range
            })
            && self.xml.element_path(locator.node_index).as_deref() == Some(locator.element_path.as_str())
    }
}

#[doc = "fpline-fuzz-entry: ecfr_xml"]
pub fn decode_ecfr<'a>(
    bytes: &'a [u8], expected_sha256: [u8; 32], source: &EcfrSource,
) -> Result<EcfrDocument<'a>, EcfrError> {
    decode_ecfr_with_limits(bytes, expected_sha256, source, EcfrLimits::default())
}

/// Validate the pin before interpreting XML. A failed decode returns no partial
/// document. Input limits are checked before hashing or allocating the tree.
pub fn decode_ecfr_with_limits<'a>(
    bytes: &'a [u8], expected_sha256: [u8; 32], source: &EcfrSource, limits: EcfrLimits,
) -> Result<EcfrDocument<'a>, EcfrError> {
    if bytes.len() > limits.xml.max_input_bytes {
        return Err(error(EcfrErrorKind::Xml(XmlErrorKind::ResourceLimit(XmlResource::InputBytes)),
            0, "XML input byte bound"));
    }
    if source.part.len() > limits.max_identity_bytes {
        return Err(limit(EcfrResource::IdentityBytes, 0));
    }
    if !(1..=50).contains(&source.title) || !valid_part(&source.part) {
        return Err(error(EcfrErrorKind::InvalidSource, 0, "source requires a CFR title and exact part"));
    }
    let source_sha256 = sha256_bytes(bytes);
    if source_sha256 != expected_sha256 {
        return Err(error(EcfrErrorKind::DigestMismatch, 0, "source bytes do not match expected SHA-256"));
    }
    let xml = parse_xml(bytes, limits.xml)?;
    let root_index = xml.root();
    let root = &xml.nodes()[root_index];
    if !root.name.namespace.is_empty() || !matches!(root.name.local.as_str(), "DIV5" | "DIV8") {
        return Err(error(EcfrErrorKind::UnsupportedDocument, root.range.start,
            "expected processed versioner PART or SECTION document"));
    }
    let mut accounting = Accounting { limits, retained: 0, paragraphs: 0 };
    accounting.retain(source.part.len(), 0)?;
    let mut divisions: Vec<EcfrDivision> = Vec::new();
    let mut sections: Vec<EcfrSection> = Vec::new();
    let mut section_index: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    // XML construction is preorder. These bounded per-node indices avoid
    // repeated ancestor walks and copying descendant text for every division.
    let mut division_at = vec![None; xml.nodes().len()];
    let mut section_at = vec![None; xml.nodes().len()];
    let mut paragraph_at = vec![false; xml.nodes().len()];
    for (index, node) in xml.nodes().iter().enumerate() {
        let parent_section = node.parent.and_then(|parent| section_at[parent]);
        let inside_paragraph = node.parent.is_some_and(|parent| paragraph_at[parent]);
        section_at[index] = parent_section;
        paragraph_at[index] = inside_paragraph;
        if node.name.local.starts_with("DIV") {
            let kind = division_kind(node)?;
            if divisions.len() >= limits.max_divisions {
                return Err(limit(EcfrResource::Divisions, node.range.start));
            }
            let parent = node.parent.and_then(|parent| division_at[parent]);
            if index != root_index && parent.is_none() {
                return Err(error(EcfrErrorKind::SchemaDrift, node.range.start,
                    "division must be a direct child of another division"));
            }
            if parent.is_some_and(|parent: usize| divisions[parent].kind.level() >= kind.level()) {
                return Err(error(EcfrErrorKind::SchemaDrift, node.range.start,
                    "division hierarchy must increase without nested sections or parts"));
            }
            require_container(node)?;
            let number = node.attribute("", "N").map(|a| a.value.as_str())
                .filter(|number| !trim_xml(number).is_empty())
                .ok_or_else(|| error(EcfrErrorKind::SchemaDrift, node.range.start, "division has no N designation"))?;
            if number.len() > limits.max_identity_bytes {
                return Err(limit(EcfrResource::IdentityBytes, node.range.start));
            }
            if kind == EcfrDivisionKind::Part && number != source.part {
                return Err(error(EcfrErrorKind::SourceScopeMismatch, node.range.start,
                    "source PART does not match admitted part"));
            }
            accounting.retain(number.len(), node.range.start)?;
            let division = divisions.len();
            let locator = make_locator(&xml, index, source_sha256, &mut accounting)?;
            divisions.push(EcfrDivision { kind, number: number.into(), parent, locator });
            division_at[index] = Some(division);
            if kind == EcfrDivisionKind::Section {
                let canonical = section_number(number);
                if !valid_section(canonical, &source.part) {
                    return Err(error(EcfrErrorKind::SourceScopeMismatch, node.range.start,
                        "section designation does not match admitted part"));
                }
                if sections.len() >= limits.max_sections {
                    return Err(limit(EcfrResource::Sections, node.range.start));
                }
                // Two owned copies: the section and its ordered lookup key.
                accounting.retain(canonical.len().saturating_mul(2), node.range.start)?;
                let section = sections.len();
                section_index.entry(canonical.into()).or_default().push(section);
                sections.push(EcfrSection { number: canonical.into(), division, heading: None, paragraphs: Vec::new() });
                section_at[index] = Some(section);
            } else if kind == EcfrDivisionKind::Appendix {
                // An appendix embedded in a section retains its complete raw
                // subtree, but its paragraphs are not regulation paragraphs.
                section_at[index] = None;
            }
            continue;
        }
        let Some(section) = parent_section else { continue; };
        if !node.name.namespace.is_empty()
            && (paragraph_name(&node.name.local) || node.name.local == "HEAD") {
            return Err(error(EcfrErrorKind::SchemaDrift, node.range.start,
                "section text element has an unsupported namespace"));
        }
        if node.name.namespace.is_empty() && paragraph_name(&node.name.local) {
            if inside_paragraph {
                return Err(error(EcfrErrorKind::SchemaDrift, node.range.start, "nested paragraph elements are unsupported"));
            }
            if accounting.paragraphs >= limits.max_paragraphs {
                return Err(limit(EcfrResource::Paragraphs, node.range.start));
            }
            accounting.paragraphs += 1;
            paragraph_at[index] = true;
            sections[section].paragraphs.push(read_text(&xml, index, source_sha256, &mut accounting)?);
        } else if node.name.namespace.is_empty() && node.name.local == "HEAD"
            && node.parent.is_some_and(|parent| division_at[parent] == Some(sections[section].division)) {
            if sections[section].heading.is_some() {
                return Err(error(EcfrErrorKind::SchemaDrift, node.range.start, "section has multiple headings"));
            }
            sections[section].heading = Some(read_text(&xml, index, source_sha256, &mut accounting)?);
        }
    }
    Ok(EcfrDocument { xml, source: source.clone(), source_sha256, divisions, sections, section_index })
}

struct Accounting {
    limits: EcfrLimits,
    retained: usize,
    paragraphs: usize,
}

impl Accounting {
    fn retain(&mut self, bytes: usize, offset: usize) -> Result<(), EcfrError> {
        self.retained = self.retained.checked_add(bytes)
            .filter(|&total| total <= self.limits.max_retained_bytes)
            .ok_or_else(|| limit(EcfrResource::RetainedBytes, offset))?;
        Ok(())
    }
}

fn make_locator(
    xml: &XmlDocument<'_>, index: usize, digest: [u8; 32], accounting: &mut Accounting,
) -> Result<EcfrLocator, EcfrError> {
    let node = &xml.nodes()[index];
    // Every element path component is '/' plus at most usize's decimal width.
    // Check a conservative bound before the XML helper allocates a path.
    let mut depth = 1usize;
    let mut parent = node.parent;
    while let Some(ancestor) = parent {
        depth += 1;
        parent = xml.nodes()[ancestor].parent;
    }
    let path_bound = depth.checked_mul(21).ok_or_else(|| limit(EcfrResource::RetainedBytes, node.range.start))?;
    if accounting.retained.checked_add(path_bound).is_none_or(|n| n > accounting.limits.max_retained_bytes) {
        return Err(limit(EcfrResource::RetainedBytes, node.range.start));
    }
    let element_path = xml.element_path(index).ok_or_else(|| error(
        EcfrErrorKind::SchemaDrift, node.range.start, "invalid XML element index"))?;
    accounting.retain(element_path.len(), node.range.start)?;
    Ok(EcfrLocator { source_sha256: digest, element_path, element_range: node.range.clone(),
        content_range: node.inner_range.clone(), node_index: index })
}

fn read_text(
    xml: &XmlDocument<'_>, index: usize, digest: [u8; 32], accounting: &mut Accounting,
) -> Result<EcfrText, EcfrError> {
    let node = &xml.nodes()[index];
    let mut text = String::new();
    let mut stack = vec![(index, 0usize)];
    while let Some((current, position)) = stack.pop() {
        let Some(content) = xml.nodes()[current].content.get(position) else { continue; };
        stack.push((current, position + 1));
        match content {
            XmlContent::Text { value, .. } => {
                if text.len().checked_add(value.len()).is_none_or(|n| n > accounting.limits.max_text_bytes) {
                    return Err(limit(EcfrResource::TextBytes, node.range.start));
                }
                accounting.retain(value.len(), node.range.start)?;
                text.push_str(value);
            }
            XmlContent::Element { node: child } => stack.push((*child, 0)),
            XmlContent::Comment { .. } | XmlContent::ProcessingInstruction { .. } => {}
        }
    }
    let raw = xml.raw(&node.range).ok_or_else(|| error(
        EcfrErrorKind::SchemaDrift, node.range.start, "invalid XML source range"))?;
    Ok(EcfrText { raw_sha256: sha256_bytes(raw.as_bytes()), text_sha256: sha256_bytes(text.as_bytes()),
        text, locator: make_locator(xml, index, digest, accounting)? })
}

fn division_kind(node: &XmlNode) -> Result<EcfrDivisionKind, EcfrError> {
    if !node.name.namespace.is_empty() {
        return Err(error(EcfrErrorKind::SchemaDrift, node.range.start, "division namespace is unsupported"));
    }
    let expected = match node.name.local.as_str() {
        "DIV5" => (EcfrDivisionKind::Part, "PART"),
        "DIV6" => (EcfrDivisionKind::Subpart, "SUBPART"),
        "DIV7" => (EcfrDivisionKind::SubjectGroup, "SUBJGRP"),
        "DIV8" => (EcfrDivisionKind::Section, "SECTION"),
        "DIV9" => (EcfrDivisionKind::Appendix, "APPENDIX"),
        _ => return Err(error(EcfrErrorKind::SchemaDrift, node.range.start, "unsupported division level")),
    };
    if node.attribute("", "TYPE").map(|a| a.value.as_str()) != Some(expected.1) {
        return Err(error(EcfrErrorKind::SchemaDrift, node.range.start, "DIV level and TYPE disagree"));
    }
    Ok(expected.0)
}

fn require_container(node: &XmlNode) -> Result<(), EcfrError> {
    if node.content.iter().any(|entry| matches!(entry, XmlContent::Text { value, .. } if !trim_xml(value).is_empty())) {
        return Err(error(EcfrErrorKind::SchemaDrift, node.range.start, "division contains unstructured text"));
    }
    Ok(())
}

fn paragraph_name(name: &str) -> bool {
    matches!(name, "P" | "PSPACE" | "FP" | "FP-DASH" | "FP1" | "FP2")
        || name.strip_prefix("P-").is_some_and(|suffix| !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()))
}

fn valid_part(part: &str) -> bool {
    !part.is_empty() && part.len() <= 512 && part.as_bytes()[0].is_ascii_digit()
        && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn valid_section(section: &str, part: &str) -> bool {
    if section.len() > 512 { return false; }
    let Some(rest) = section.strip_prefix(part).and_then(|s| s.strip_prefix('.')) else { return false; };
    !rest.is_empty() && rest.as_bytes()[0].is_ascii_alphanumeric()
        && rest.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.'))
}

fn section_number(value: &str) -> &str {
    let value = trim_xml(value);
    value.strip_prefix('§').map(trim_xml).unwrap_or(value)
}

fn trim_xml(value: &str) -> &str { value.trim_matches([' ', '\t', '\r', '\n']) }
fn error(kind: EcfrErrorKind, offset: usize, detail: &'static str) -> EcfrError {
    EcfrError { kind, offset, detail }
}
fn limit(resource: EcfrResource, offset: usize) -> EcfrError {
    error(EcfrErrorKind::ResourceLimit(resource), offset, "eCFR resource bound")
}
