//! Bounded, sans-I/O XML substrate for instance and local taxonomy decoding.
//!
//! This is an intentionally restricted XML 1.0 / Namespaces 1.0 reader: input
//! must be UTF-8 and DTDs are forbidden. Only the five predefined entities and
//! numeric character references are expanded. It never resolves a URI. The
//! namespace-name profile accepts ASCII URI-reference characters and complete
//! percent escapes, as specified by Namespaces 1.0's RFC 3986 reference; raw
//! Unicode IRIs require percent encoding. It does not validate URI schemes,
//! interpret URI components, or normalize namespace identity strings. The
//! grammar, character ranges and normalization follow W3C XML 1.0, fifth
//! edition (<https://www.w3.org/TR/REC-xml/>), and Namespaces 1.0, third edition
//! (<https://www.w3.org/TR/xml-names/>). Exact source bytes remain available
//! alongside normalized values; source locations are UTF-8 byte offsets.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::Range;
use std::sync::Arc;

pub const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";
pub const XMLNS_NAMESPACE: &str = "http://www.w3.org/2000/xmlns/";

/// Identity of this decoder's source, for a parser that pins its own
/// implementation and delegates its XML reading here.
pub fn decoder_fingerprint() -> fpline_core::Digest {
    fpline_core::hash::hash(include_str!("xml.rs").as_bytes())
}

/// A name's identity is its namespace URI and local part, never its prefix.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ExpandedName {
    pub namespace: String,
    pub local: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct XmlLimits {
    pub max_input_bytes: usize,
    /// Includes the root and self-closing elements.
    pub max_depth: usize,
    pub max_nodes: usize,
    /// Includes namespace declaration attributes.
    pub max_attributes: usize,
    pub max_attributes_per_element: usize,
    /// Text, comments, processing instructions and child-element entries.
    pub max_content_nodes: usize,
    /// Aggregate decoded UTF-8 text, attribute values and PI data.
    pub max_text_bytes: usize,
    /// Cumulative owned string bytes, including names and copied scopes.
    /// This also bounds temporary strings; released allocations do not refund it.
    pub max_owned_bytes: usize,
    pub max_name_bytes: usize,
    /// Cumulative entries allocated for namespace maps, including scope copies.
    pub max_namespace_entries: usize,
}

impl Default for XmlLimits {
    fn default() -> Self {
        Self {
            max_input_bytes: 32 * 1024 * 1024,
            max_depth: 128,
            max_nodes: 250_000,
            max_attributes: 1_000_000,
            max_attributes_per_element: 256,
            max_content_nodes: 1_000_000,
            max_text_bytes: 64 * 1024 * 1024,
            max_owned_bytes: 128 * 1024 * 1024,
            max_name_bytes: 4096,
            max_namespace_entries: 1_000_000,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum XmlResource {
    InputBytes,
    Depth,
    Nodes,
    Attributes,
    AttributesPerElement,
    ContentNodes,
    TextBytes,
    OwnedBytes,
    NameBytes,
    NamespaceEntries,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum XmlErrorKind {
    Truncated,
    MalformedXml,
    InvalidUtf8,
    InvalidNamespace,
    ForbiddenDtd,
    UnknownEntity,
    UnsupportedEncoding,
    UnsupportedVersion,
    ResourceLimit(XmlResource),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct XmlError {
    pub kind: XmlErrorKind,
    /// Byte offset into the original input, or its length for an EOF error.
    pub offset: usize,
    pub detail: &'static str,
}

impl fmt::Display for XmlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} at byte {}: {}", self.kind, self.offset, self.detail)
    }
}

impl std::error::Error for XmlError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct XmlAttribute {
    pub name: ExpandedName,
    pub lexical_name: String,
    /// XML-normalized value; character-reference whitespace is preserved.
    pub value: String,
    /// Name through closing quotation mark, excluding preceding whitespace.
    pub range: Range<usize>,
    /// Original value between quotation marks, without decoding references.
    pub value_range: Range<usize>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum XmlContent {
    Text {
        value: String,
        /// Full lexical span; includes CDATA delimiters when `cdata` is true.
        range: Range<usize>,
        cdata: bool,
    },
    Element {
        node: usize,
    },
    Comment {
        range: Range<usize>,
    },
    ProcessingInstruction {
        target: String,
        data: String,
        range: Range<usize>,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct XmlDeclaration {
    pub range: Range<usize>,
    pub standalone: Option<bool>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct XmlNode {
    pub name: ExpandedName,
    pub lexical_name: String,
    /// Namespace declarations are available in `namespaces` and raw source.
    pub attributes: Vec<XmlAttribute>,
    /// Element children in source order; comments and text are not children.
    pub children: Vec<usize>,
    pub content: Vec<XmlContent>,
    pub parent: Option<usize>,
    pub range: Range<usize>,
    /// Between the opening and closing tags; empty for a self-closing element.
    pub inner_range: Range<usize>,
    /// Unchanged scopes share storage; the implicit `xml` prefix is included.
    pub namespaces: Arc<BTreeMap<String, String>>,
    ordinal: usize,
    max_name_bytes: usize,
}

impl XmlNode {
    pub fn attribute(&self, namespace: &str, local: &str) -> Option<&XmlAttribute> {
        self.attributes
            .iter()
            .find(|attribute| attribute.name.namespace == namespace && attribute.name.local == local)
    }

    /// Resolve a QName-valued attribute or text token in this element's scope.
    /// No whitespace is trimmed: XSD datatype whitespace handling belongs to
    /// the caller. The default namespace applies to an unprefixed QName value.
    /// Errors refer to the owning element because the token may be detached.
    pub fn resolve_qname(&self, value: &str) -> Result<ExpandedName, XmlError> {
        if value.len() > self.max_name_bytes {
            return Err(limit(XmlResource::NameBytes, self.range.start));
        }
        let (namespace, local) = expanded_parts(value, &self.namespaces, true, self.range.start)?;
        Ok(ExpandedName {
            namespace: namespace.to_owned(),
            local: local.to_owned(),
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct XmlDocument<'a> {
    source: &'a str,
    nodes: Vec<XmlNode>,
    root: usize,
    declaration: Option<XmlDeclaration>,
    prolog: Vec<XmlContent>,
    epilog: Vec<XmlContent>,
    limits: XmlLimits,
}

impl<'a> XmlDocument<'a> {
    pub fn source(&self) -> &'a str {
        self.source
    }

    pub fn root(&self) -> usize {
        self.root
    }

    pub fn node(&self, index: usize) -> Option<&XmlNode> {
        self.nodes.get(index)
    }

    pub fn nodes(&self) -> &[XmlNode] {
        &self.nodes
    }

    pub fn declaration(&self) -> Option<&XmlDeclaration> {
        self.declaration.as_ref()
    }

    pub fn prolog(&self) -> &[XmlContent] {
        &self.prolog
    }

    pub fn epilog(&self) -> &[XmlContent] {
        &self.epilog
    }

    /// Invalid, reversed, or non-character-boundary ranges return `None`.
    pub fn raw(&self, range: &Range<usize>) -> Option<&'a str> {
        self.source.get(range.clone())
    }

    /// Flatten all descendant text in document order, excluding comments/PIs.
    /// The traversal is iterative, and the result is bounded by the text limit.
    pub fn text_content(&self, index: usize) -> Result<String, XmlError> {
        let node = self.nodes.get(index).ok_or_else(|| {
            error(XmlErrorKind::MalformedXml, self.source.len(), "invalid node index")
        })?;
        let offset = node.range.start;
        let mut output = String::new();
        let mut stack = vec![(index, 0_usize)];
        while let Some((node_index, content_index)) = stack.pop() {
            let current = &self.nodes[node_index];
            let Some(content) = current.content.get(content_index) else {
                continue;
            };
            stack.push((node_index, content_index + 1));
            match content {
                XmlContent::Text { value, .. } => {
                    bounded_sum(output.len(), value.len(), self.limits.max_text_bytes, XmlResource::TextBytes, offset)?;
                    output.push_str(value);
                }
                XmlContent::Element { node } => stack.push((*node, 0)),
                XmlContent::Comment { .. } | XmlContent::ProcessingInstruction { .. } => {}
            }
        }
        Ok(output)
    }

    /// Stable, prefix-independent path of one-based element-child positions.
    /// The document root is `/1`; its second element child is `/1/2`.
    pub fn element_path(&self, index: usize) -> Option<String> {
        let mut current = self.nodes.get(index)?;
        let mut positions = vec![current.ordinal];
        while let Some(parent) = current.parent {
            current = self.nodes.get(parent)?;
            positions.push(current.ordinal);
        }
        let mut path = String::new();
        for position in positions.into_iter().rev() {
            path.push('/');
            path.push_str(&position.to_string());
        }
        Some(path)
    }
}

/// Decode one complete UTF-8 document. No partial tree is returned on error.
pub fn parse_xml(bytes: &[u8], limits: XmlLimits) -> Result<XmlDocument<'_>, XmlError> {
    if bytes.len() > limits.max_input_bytes {
        return Err(limit(XmlResource::InputBytes, 0));
    }
    if bytes.starts_with(&[0xff, 0xfe])
        || bytes.starts_with(&[0xfe, 0xff])
        || bytes.starts_with(&[0, 0, 0xfe, 0xff])
        || bytes.starts_with(&[0, 0, 0, b'<'])
        || bytes.starts_with(&[0, b'<', 0, b'?'])
    {
        return Err(error(XmlErrorKind::UnsupportedEncoding, 0, "only UTF-8 XML is supported"));
    }
    let source = std::str::from_utf8(bytes).map_err(|failure| {
        error(XmlErrorKind::InvalidUtf8, failure.valid_up_to(), "input is not UTF-8")
    })?;
    for (offset, value) in source.char_indices() {
        if !is_xml_character(value) {
            return Err(error(XmlErrorKind::MalformedXml, offset, "character is forbidden by XML 1.0"));
        }
    }
    Parser::new(source, limits)?.parse()
}

struct RawAttribute<'a> {
    name: &'a str,
    value: String,
    range: Range<usize>,
    value_range: Range<usize>,
}

struct Parser<'a> {
    source: &'a str,
    pos: usize,
    limits: XmlLimits,
    nodes: Vec<XmlNode>,
    stack: Vec<usize>,
    root: Option<usize>,
    declaration: Option<XmlDeclaration>,
    prolog: Vec<XmlContent>,
    epilog: Vec<XmlContent>,
    base_namespaces: Arc<BTreeMap<String, String>>,
    attributes: usize,
    content_nodes: usize,
    text_bytes: usize,
    owned_bytes: usize,
    namespace_entries: usize,
}

#[derive(Clone, Copy)]
enum TextMode {
    Text,
    Attribute,
    Literal,
}

impl<'a> Parser<'a> {
    fn new(source: &'a str, limits: XmlLimits) -> Result<Self, XmlError> {
        // Charge the built-in namespace before allocating its map or strings.
        bounded_sum(0, 1, limits.max_namespace_entries, XmlResource::NamespaceEntries, 0)?;
        let owned_bytes = bounded_sum(0, 3 + XML_NAMESPACE.len(), limits.max_owned_bytes, XmlResource::OwnedBytes, 0)?;
        let mut namespaces = BTreeMap::new();
        namespaces.insert("xml".to_owned(), XML_NAMESPACE.to_owned());
        Ok(Self {
            source,
            pos: if source.starts_with('\u{feff}') { 3 } else { 0 },
            limits,
            nodes: Vec::new(),
            stack: Vec::new(),
            root: None,
            declaration: None,
            prolog: Vec::new(),
            epilog: Vec::new(),
            base_namespaces: Arc::new(namespaces),
            attributes: 0,
            content_nodes: 0,
            text_bytes: 0,
            owned_bytes,
            namespace_entries: 1,
        })
    }

    fn parse(mut self) -> Result<XmlDocument<'a>, XmlError> {
        if self.remaining().starts_with("<?xml")
            && self.source.as_bytes().get(self.pos + 5).is_some_and(|byte| is_space(*byte))
        {
            self.parse_declaration()?;
        }
        while self.pos < self.source.len() {
            if self.remaining().starts_with("<!--") {
                self.parse_comment()?;
            } else if self.remaining().starts_with("<![CDATA[") {
                self.parse_cdata()?;
            } else if self.remaining().starts_with("<?") {
                self.parse_pi()?;
            } else if self.remaining().starts_with("<!DOCTYPE") || self.remaining().starts_with("<!ENTITY") {
                return Err(error(XmlErrorKind::ForbiddenDtd, self.pos, "DTD and entity declarations are forbidden"));
            } else if self.remaining().starts_with("<!") {
                return Err(error(XmlErrorKind::MalformedXml, self.pos, "unsupported markup declaration"));
            } else if self.remaining().starts_with("</") {
                self.parse_end()?;
            } else if self.remaining().starts_with('<') {
                self.parse_start()?;
            } else {
                self.parse_text()?;
            }
        }
        if !self.stack.is_empty() {
            return Err(error(XmlErrorKind::Truncated, self.pos, "element has no closing tag"));
        }
        let root = self.root.ok_or_else(|| error(XmlErrorKind::Truncated, self.pos, "document has no root element"))?;
        Ok(XmlDocument {
            source: self.source,
            nodes: self.nodes,
            root,
            declaration: self.declaration,
            prolog: self.prolog,
            epilog: self.epilog,
            limits: self.limits,
        })
    }

    fn parse_declaration(&mut self) -> Result<(), XmlError> {
        let start = self.pos;
        self.pos += 5;
        self.skip_space();
        let (name, _) = self.read_name()?;
        if name != "version" {
            return Err(error(XmlErrorKind::MalformedXml, self.pos, "XML declaration must begin with version"));
        }
        let version = self.declaration_value()?;
        if self.source.get(version.clone()) != Some("1.0") {
            return Err(error(XmlErrorKind::UnsupportedVersion, version.start, "only XML 1.0 is supported"));
        }
        let mut encoding_seen = false;
        let mut standalone = None;
        loop {
            let separated = self.skip_space();
            if self.remaining().starts_with("?>") {
                self.pos += 2;
                break;
            }
            if !separated {
                return Err(self.syntax("declaration fields require whitespace"));
            }
            let (name, range) = self.read_name()?;
            let value_range = self.declaration_value()?;
            let value = &self.source[value_range.clone()];
            match name {
                "encoding" if !encoding_seen && standalone.is_none() => {
                    if !value.eq_ignore_ascii_case("UTF-8") {
                        return Err(error(XmlErrorKind::UnsupportedEncoding, value_range.start, "only UTF-8 XML is supported"));
                    }
                    encoding_seen = true;
                }
                "standalone" if standalone.is_none() => {
                    standalone = Some(match value {
                        "yes" => true,
                        "no" => false,
                        _ => return Err(error(XmlErrorKind::MalformedXml, value_range.start, "standalone must be yes or no")),
                    });
                }
                _ => return Err(error(XmlErrorKind::MalformedXml, range.start, "invalid or repeated XML declaration field")),
            }
        }
        self.declaration = Some(XmlDeclaration { range: start..self.pos, standalone });
        Ok(())
    }

    fn declaration_value(&mut self) -> Result<Range<usize>, XmlError> {
        self.skip_space();
        self.expect(b'=', "expected equals sign")?;
        self.skip_space();
        let range = self.quoted_range()?;
        if self.source[range.clone()].contains('&') {
            return Err(error(XmlErrorKind::MalformedXml, range.start, "references are not allowed in the XML declaration"));
        }
        Ok(range)
    }

    fn parse_start(&mut self) -> Result<(), XmlError> {
        let start = self.pos;
        if self.stack.is_empty() && self.root.is_some() {
            return Err(error(XmlErrorKind::MalformedXml, start, "document contains multiple roots"));
        }
        bounded_sum(self.nodes.len(), 1, self.limits.max_nodes, XmlResource::Nodes, start)?;
        bounded_sum(self.stack.len(), 1, self.limits.max_depth, XmlResource::Depth, start)?;
        self.pos += 1;
        let (lexical_name, name_range) = self.read_name()?;
        qname_parts(lexical_name, name_range.start)?;
        let mut raw_attributes = Vec::new();
        let mut lexical_attributes = BTreeSet::new();
        let self_closing;
        loop {
            let separated = self.skip_space();
            if self.remaining().starts_with("/>") {
                self.pos += 2;
                self_closing = true;
                break;
            }
            if self.remaining().starts_with('>') {
                self.pos += 1;
                self_closing = false;
                break;
            }
            if !separated {
                return Err(self.syntax("attributes require whitespace or tag terminator"));
            }
            bounded_sum(raw_attributes.len(), 1, self.limits.max_attributes_per_element, XmlResource::AttributesPerElement, self.pos)?;
            self.attributes = bounded_sum(self.attributes, 1, self.limits.max_attributes, XmlResource::Attributes, self.pos)?;
            let attribute_start = self.pos;
            let (name, _) = self.read_name()?;
            qname_parts(name, attribute_start)?;
            if !lexical_attributes.insert(name) {
                return Err(error(XmlErrorKind::MalformedXml, attribute_start, "duplicate attribute name"));
            }
            self.skip_space();
            self.expect(b'=', "expected attribute equals sign")?;
            self.skip_space();
            let value_range = self.quoted_range()?;
            let value = self.decode(value_range.clone(), TextMode::Attribute)?;
            raw_attributes.push(RawAttribute { name, value, range: attribute_start..self.pos, value_range });
        }
        let parent = self.stack.last().copied();
        let inherited = parent.map_or_else(|| Arc::clone(&self.base_namespaces), |id| Arc::clone(&self.nodes[id].namespaces));
        let namespaces = self.namespace_scope(inherited, &raw_attributes, start)?;
        let (namespace, local) = expanded_parts(lexical_name, &namespaces, true, name_range.start)?;
        let name = ExpandedName { namespace: self.owned(namespace, start)?, local: self.owned(local, start)? };
        let lexical_name = self.owned(lexical_name, start)?;
        let mut attributes = Vec::new();
        let mut expanded_attributes = BTreeSet::new();
        for attribute in raw_attributes {
            if namespace_prefix(attribute.name).is_some() {
                continue;
            }
            let (namespace, local) = expanded_parts(attribute.name, &namespaces, false, attribute.range.start)?;
            if !expanded_attributes.insert((namespace, local)) {
                return Err(error(XmlErrorKind::InvalidNamespace, attribute.range.start, "duplicate expanded attribute name"));
            }
            attributes.push(XmlAttribute {
                name: ExpandedName {
                    namespace: self.owned(namespace, attribute.range.start)?,
                    local: self.owned(local, attribute.range.start)?,
                },
                lexical_name: self.owned(attribute.name, attribute.range.start)?,
                value: attribute.value,
                range: attribute.range,
                value_range: attribute.value_range,
            });
        }
        let id = self.nodes.len();
        let ordinal = match parent {
            Some(parent) => self.nodes[parent].children.len() + 1,
            None => 1,
        };
        // Account the parent content entry before growing either child vector.
        if parent.is_some() {
            self.charge_content(start)?;
        }
        self.nodes.push(XmlNode {
            name,
            lexical_name,
            attributes,
            children: Vec::new(),
            content: Vec::new(),
            parent,
            range: start..self.pos,
            inner_range: self.pos..self.pos,
            namespaces,
            ordinal,
            max_name_bytes: self.limits.max_name_bytes,
        });
        if let Some(parent) = parent {
            self.nodes[parent].children.push(id);
            self.nodes[parent].content.push(XmlContent::Element { node: id });
        } else {
            self.root = Some(id);
        }
        if !self_closing {
            self.stack.push(id);
        }
        Ok(())
    }

    fn namespace_scope(&mut self, inherited: Arc<BTreeMap<String, String>>, attributes: &[RawAttribute<'_>], offset: usize) -> Result<Arc<BTreeMap<String, String>>, XmlError> {
        if !attributes.iter().any(|attribute| namespace_prefix(attribute.name).is_some()) {
            return Ok(inherited);
        }
        self.namespace_entries = bounded_sum(self.namespace_entries, inherited.len(), self.limits.max_namespace_entries, XmlResource::NamespaceEntries, offset)?;
        for (prefix, uri) in inherited.iter() {
            self.charge_owned(prefix.len(), offset)?;
            self.charge_owned(uri.len(), offset)?;
        }
        let mut scope = (*inherited).clone();
        for attribute in attributes {
            let Some(prefix) = namespace_prefix(attribute.name) else {
                continue;
            };
            let uri = attribute.value.as_str();
            let offset = attribute.value_range.start;
            if prefix == "xmlns"
                || uri == XMLNS_NAMESPACE
                || (prefix == "xml" && uri != XML_NAMESPACE)
                || (prefix != "xml" && uri == XML_NAMESPACE)
                || (!prefix.is_empty() && uri.is_empty())
                || !namespace_uri_characters_are_valid(uri)
            {
                return Err(error(XmlErrorKind::InvalidNamespace, offset, "illegal namespace binding"));
            }
            if prefix.is_empty() && uri.is_empty() {
                scope.remove("");
            } else {
                self.namespace_entries = bounded_sum(self.namespace_entries, 1, self.limits.max_namespace_entries, XmlResource::NamespaceEntries, offset)?;
                let prefix = self.owned(prefix, offset)?;
                let uri = self.owned(uri, offset)?;
                scope.insert(prefix, uri);
            }
        }
        Ok(Arc::new(scope))
    }

    fn parse_end(&mut self) -> Result<(), XmlError> {
        let start = self.pos;
        self.pos += 2;
        let (name, name_range) = self.read_name()?;
        qname_parts(name, name_range.start)?;
        self.skip_space();
        self.expect(b'>', "expected end-tag terminator")?;
        let id = self.stack.pop().ok_or_else(|| error(XmlErrorKind::MalformedXml, start, "end tag has no open element"))?;
        let node = &mut self.nodes[id];
        if node.lexical_name != name {
            return Err(error(XmlErrorKind::MalformedXml, name_range.start, "end tag does not match start tag"));
        }
        node.inner_range.end = start;
        node.range.end = self.pos;
        Ok(())
    }

    fn parse_text(&mut self) -> Result<(), XmlError> {
        let start = self.pos;
        let length = self.remaining().find('<').unwrap_or(self.remaining().len());
        self.pos += length;
        let raw = &self.source[start..self.pos];
        if self.stack.is_empty() && !raw.bytes().all(is_space) {
            return Err(error(XmlErrorKind::MalformedXml, start, "only whitespace is allowed outside the root element"));
        }
        if let Some(relative) = raw.find("]]>") {
            return Err(error(XmlErrorKind::MalformedXml, start + relative, "CDATA terminator in ordinary text"));
        }
        self.charge_content(start)?;
        let value = self.decode(start..self.pos, TextMode::Text)?;
        self.append_content(XmlContent::Text { value, range: start..self.pos, cdata: false });
        Ok(())
    }

    fn parse_comment(&mut self) -> Result<(), XmlError> {
        let start = self.pos;
        self.pos += 4;
        let relative = self.remaining().find("--").ok_or_else(|| error(XmlErrorKind::Truncated, self.source.len(), "unterminated comment"))?;
        self.pos += relative;
        if !self.remaining().starts_with("-->") {
            return Err(error(XmlErrorKind::MalformedXml, self.pos, "double hyphen inside comment"));
        }
        self.pos += 3;
        self.charge_content(start)?;
        self.append_content(XmlContent::Comment { range: start..self.pos });
        Ok(())
    }

    fn parse_cdata(&mut self) -> Result<(), XmlError> {
        let start = self.pos;
        if self.stack.is_empty() {
            return Err(error(XmlErrorKind::MalformedXml, start, "CDATA is only allowed inside an element"));
        }
        self.pos += 9;
        let text_start = self.pos;
        let relative = self.remaining().find("]]>").ok_or_else(|| error(XmlErrorKind::Truncated, self.source.len(), "unterminated CDATA section"))?;
        self.pos += relative;
        self.charge_content(start)?;
        let value = self.decode(text_start..self.pos, TextMode::Literal)?;
        self.pos += 3;
        self.append_content(XmlContent::Text { value, range: start..self.pos, cdata: true });
        Ok(())
    }

    fn parse_pi(&mut self) -> Result<(), XmlError> {
        let start = self.pos;
        self.pos += 2;
        let (target, target_range) = self.read_name()?;
        if !is_ncname(target) || target.eq_ignore_ascii_case("xml") {
            return Err(error(XmlErrorKind::MalformedXml, target_range.start, "invalid or reserved processing-instruction target"));
        }
        let separated = self.skip_space();
        if !separated && !self.remaining().starts_with("?>") {
            return Err(self.syntax("processing-instruction data requires whitespace"));
        }
        let data_start = self.pos;
        let relative = self.remaining().find("?>").ok_or_else(|| error(XmlErrorKind::Truncated, self.source.len(), "unterminated processing instruction"))?;
        self.pos += relative;
        self.charge_content(start)?;
        let target = self.owned(target, target_range.start)?;
        let data = self.decode(data_start..self.pos, TextMode::Literal)?;
        self.pos += 2;
        self.append_content(XmlContent::ProcessingInstruction { target, data, range: start..self.pos });
        Ok(())
    }

    fn append_content(&mut self, content: XmlContent) {
        if let Some(id) = self.stack.last() {
            self.nodes[*id].content.push(content);
        } else if self.root.is_some() {
            self.epilog.push(content);
        } else {
            self.prolog.push(content);
        }
    }

    fn decode(&mut self, range: Range<usize>, mode: TextMode) -> Result<String, XmlError> {
        let mut result = String::new();
        let mut cursor = range.start;
        while cursor < range.end {
            let value = self.source[cursor..range.end].chars().next().ok_or_else(|| error(XmlErrorKind::Truncated, cursor, "missing character"))?;
            let offset = cursor;
            cursor += value.len_utf8();
            let decoded = if value == '&' && !matches!(mode, TextMode::Literal) {
                let relative = self.source[cursor..range.end].find(';').ok_or_else(|| error(XmlErrorKind::MalformedXml, offset, "unterminated entity reference"))?;
                let end = cursor + relative;
                let reference = &self.source[cursor..end];
                cursor = end + 1;
                decode_reference(reference, offset)?
            } else if value == '\r' {
                if self.source.as_bytes().get(cursor) == Some(&b'\n') && cursor < range.end {
                    cursor += 1;
                }
                if matches!(mode, TextMode::Attribute) { ' ' } else { '\n' }
            } else if matches!(mode, TextMode::Attribute) && matches!(value, '\n' | '\t') {
                ' '
            } else {
                value
            };
            let bytes = decoded.len_utf8();
            self.text_bytes = bounded_sum(self.text_bytes, bytes, self.limits.max_text_bytes, XmlResource::TextBytes, offset)?;
            self.charge_owned(bytes, offset)?;
            result.push(decoded);
        }
        Ok(result)
    }

    fn read_name(&mut self) -> Result<(&'a str, Range<usize>), XmlError> {
        let start = self.pos;
        let Some(first) = self.remaining().chars().next() else {
            return Err(error(XmlErrorKind::Truncated, start, "missing XML name"));
        };
        if !is_name_start(first) {
            return Err(error(XmlErrorKind::MalformedXml, start, "invalid XML name start"));
        }
        self.pos += first.len_utf8();
        while let Some(character) = self.remaining().chars().next() {
            if !is_name_character(character) {
                break;
            }
            self.pos += character.len_utf8();
            if self.pos - start > self.limits.max_name_bytes {
                return Err(limit(XmlResource::NameBytes, start));
            }
        }
        if self.pos - start > self.limits.max_name_bytes {
            return Err(limit(XmlResource::NameBytes, start));
        }
        Ok((&self.source[start..self.pos], start..self.pos))
    }

    fn quoted_range(&mut self) -> Result<Range<usize>, XmlError> {
        let quote = *self.source.as_bytes().get(self.pos).ok_or_else(|| error(XmlErrorKind::Truncated, self.pos, "missing quoted value"))?;
        if !matches!(quote, b'\'' | b'"') {
            return Err(error(XmlErrorKind::MalformedXml, self.pos, "attribute value must be quoted"));
        }
        self.pos += 1;
        let start = self.pos;
        while let Some(byte) = self.source.as_bytes().get(self.pos) {
            if *byte == quote {
                let range = start..self.pos;
                self.pos += 1;
                return Ok(range);
            }
            if *byte == b'<' {
                return Err(error(XmlErrorKind::MalformedXml, self.pos, "literal less-than sign in attribute value"));
            }
            // Delimiters are ASCII, so advancing bytes cannot split a returned span.
            self.pos += 1;
        }
        Err(error(XmlErrorKind::Truncated, self.pos, "unterminated quoted value"))
    }

    fn remaining(&self) -> &'a str {
        &self.source[self.pos..]
    }

    fn skip_space(&mut self) -> bool {
        let start = self.pos;
        while self.source.as_bytes().get(self.pos).is_some_and(|byte| is_space(*byte)) {
            self.pos += 1;
        }
        self.pos != start
    }

    fn expect(&mut self, byte: u8, detail: &'static str) -> Result<(), XmlError> {
        if self.source.as_bytes().get(self.pos) != Some(&byte) {
            return Err(self.syntax(detail));
        }
        self.pos += 1;
        Ok(())
    }

    fn syntax(&self, detail: &'static str) -> XmlError {
        error(if self.pos == self.source.len() { XmlErrorKind::Truncated } else { XmlErrorKind::MalformedXml }, self.pos, detail)
    }

    fn charge_content(&mut self, offset: usize) -> Result<(), XmlError> {
        self.content_nodes = bounded_sum(self.content_nodes, 1, self.limits.max_content_nodes, XmlResource::ContentNodes, offset)?;
        Ok(())
    }

    fn charge_owned(&mut self, bytes: usize, offset: usize) -> Result<(), XmlError> {
        self.owned_bytes = bounded_sum(self.owned_bytes, bytes, self.limits.max_owned_bytes, XmlResource::OwnedBytes, offset)?;
        Ok(())
    }

    fn owned(&mut self, value: &str, offset: usize) -> Result<String, XmlError> {
        self.charge_owned(value.len(), offset)?;
        Ok(value.to_owned())
    }
}

fn expanded_parts<'a>(name: &'a str, namespaces: &'a BTreeMap<String, String>, use_default: bool, offset: usize) -> Result<(&'a str, &'a str), XmlError> {
    let (prefix, local) = qname_parts(name, offset)?;
    let namespace = match prefix {
        Some("xmlns") => return Err(error(XmlErrorKind::InvalidNamespace, offset, "xmlns is reserved for namespace declarations")),
        Some(prefix) => namespaces.get(prefix).map(String::as_str).ok_or_else(|| error(XmlErrorKind::InvalidNamespace, offset, "undeclared namespace prefix"))?,
        None if use_default => namespaces.get("").map_or("", String::as_str),
        None => "",
    };
    Ok((namespace, local))
}

fn qname_parts(name: &str, offset: usize) -> Result<(Option<&str>, &str), XmlError> {
    let parts = match name.split_once(':') {
        Some((prefix, local)) if is_ncname(prefix) && is_ncname(local) => (Some(prefix), local),
        None if is_ncname(name) => (None, name),
        _ => return Err(error(XmlErrorKind::InvalidNamespace, offset, "invalid qualified name")),
    };
    Ok(parts)
}

fn namespace_prefix(name: &str) -> Option<&str> {
    if name == "xmlns" { Some("") } else { name.strip_prefix("xmlns:") }
}

fn namespace_uri_characters_are_valid(uri: &str) -> bool {
    let mut bytes = uri.bytes();
    while let Some(byte) = bytes.next() {
        if byte <= b' ' || byte >= 0x7f || matches!(byte, b'<' | b'>' | b'"' | b'{' | b'}' | b'|' | b'\\' | b'^' | b'`') {
            return false;
        }
        if byte == b'%' && !(bytes.next().is_some_and(|byte| byte.is_ascii_hexdigit()) && bytes.next().is_some_and(|byte| byte.is_ascii_hexdigit())) {
            return false;
        }
    }
    true
}

fn decode_reference(reference: &str, offset: usize) -> Result<char, XmlError> {
    match reference {
        "amp" => return Ok('&'),
        "lt" => return Ok('<'),
        "gt" => return Ok('>'),
        "apos" => return Ok('\''),
        "quot" => return Ok('"'),
        _ => {}
    }
    if let Some(number) = reference.strip_prefix('#') {
        let (radix, digits) = match number.strip_prefix('x') {
            Some(hex) => (16_u32, hex),
            None => (10_u32, number),
        };
        if digits.is_empty() {
            return Err(error(XmlErrorKind::MalformedXml, offset, "empty numeric character reference"));
        }
        let mut value = 0_u32;
        for byte in digits.bytes() {
            let digit = match byte {
                b'0'..=b'9' => u32::from(byte - b'0'),
                b'a'..=b'f' if radix == 16 => u32::from(byte - b'a') + 10,
                b'A'..=b'F' if radix == 16 => u32::from(byte - b'A') + 10,
                _ => return Err(error(XmlErrorKind::MalformedXml, offset, "invalid numeric character reference")),
            };
            value = value.checked_mul(radix).and_then(|value| value.checked_add(digit)).ok_or_else(|| error(XmlErrorKind::MalformedXml, offset, "numeric character reference overflows Unicode"))?;
        }
        return char::from_u32(value).filter(|value| is_xml_character(*value)).ok_or_else(|| error(XmlErrorKind::MalformedXml, offset, "numeric reference is not an XML character"));
    }
    if !is_ncname(reference) {
        return Err(error(XmlErrorKind::MalformedXml, offset, "invalid entity reference"));
    }
    Err(error(XmlErrorKind::UnknownEntity, offset, "only predefined entities are supported"))
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
}

fn is_xml_character(value: char) -> bool {
    matches!(value as u32, 0x9 | 0xa | 0xd | 0x20..=0xd7ff | 0xe000..=0xfffd | 0x10000..=0x10ffff)
}

/// XML 1.0 fifth-edition NCName, including the specified non-ASCII ranges.
pub fn is_ncname(name: &str) -> bool {
    let mut characters = name.chars();
    characters.next().is_some_and(|value| value != ':' && is_name_start(value))
        && characters.all(|value| value != ':' && is_name_character(value))
}

fn is_name_start(value: char) -> bool {
    matches!(value,
        ':' | '_' | 'A'..='Z' | 'a'..='z'
        | '\u{c0}'..='\u{d6}' | '\u{d8}'..='\u{f6}' | '\u{f8}'..='\u{2ff}'
        | '\u{370}'..='\u{37d}' | '\u{37f}'..='\u{1fff}'
        | '\u{200c}'..='\u{200d}' | '\u{2070}'..='\u{218f}'
        | '\u{2c00}'..='\u{2fef}' | '\u{3001}'..='\u{d7ff}'
        | '\u{f900}'..='\u{fdcf}' | '\u{fdf0}'..='\u{fffd}'
        | '\u{10000}'..='\u{effff}')
}

fn is_name_character(value: char) -> bool {
    is_name_start(value) || matches!(value, '-' | '.' | '0'..='9' | '\u{b7}' | '\u{300}'..='\u{36f}' | '\u{203f}'..='\u{2040}')
}

fn bounded_sum(current: usize, additional: usize, maximum: usize, resource: XmlResource, offset: usize) -> Result<usize, XmlError> {
    current.checked_add(additional).filter(|value| *value <= maximum).ok_or_else(|| limit(resource, offset))
}

fn limit(resource: XmlResource, offset: usize) -> XmlError {
    error(XmlErrorKind::ResourceLimit(resource), offset, "XML resource limit exceeded")
}

fn error(kind: XmlErrorKind, offset: usize, detail: &'static str) -> XmlError {
    XmlError { kind, offset, detail }
}
