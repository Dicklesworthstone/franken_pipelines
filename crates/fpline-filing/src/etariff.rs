//! Lossless, bounded FERC eTariff **export** XML reader (BD-063).
//!
//! Wire profile: the public September 2015 FERC eTariff Viewer Guide,
//! pp. 35–45, especially the export schema on pp. 44–45:
//! <https://www.ferc.gov/sites/default/files/2020-06/etariff-viewer-guide.pdf>.
//! Export V1 is different from submission V1/V2 (`etariff.xsd`). The latter
//! and unknown export versions are refused, never treated as this profile.
//!
//! This reads supplied bytes, not a network endpoint. The export timestamp is
//! the creation time of an export, not publication evidence. Status strings and
//! proposed/current effective dates remain source statements. The viewer's
//! disclaimer requires Commission orders to establish operative terms; no
//! LegalFact, effective interval or supersession authority is minted here.
//! Text and embedded payloads are untrusted data. Payloads are never executed,
//! rendered or fetched, and RTF control words never cause external effects.

use fpline_time::CivilDate;
use fpline_xbrl::sha256::sha256_bytes;
use fpline_xbrl::xml::{XmlContent, XmlDocument, XmlErrorKind, XmlLimits, XmlNode, parse_xml};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::Range;

pub const ETARIFF_PARSER_ID: &str = "fpline-filing.etariff-export";
pub const ETARIFF_PARSER_VERSION: &str = "1";
pub const ETARIFF_EXPORT_NAMESPACE: &str = "http://ferc.gov/etariffExport.xsd";
const XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";

const HEADER_FIELDS: &[&str] = &[
    "tariff_id", "tariff_title", "company_id", "tariff_export_date",
    "schema_version", "export_schema_version",
];
const RECORD_FIELDS: &[&str] = &[
    "record_id", "option_code", "record_title", "record_content_desc",
    "record_version_num", "record_narrative_name", "collation_value",
    "record_parent_id", "proposed_effective_date", "priority_order",
    "record_content_type_code", "record_binary_data", "record_plain_text",
    "record_change_type", "filing_id", "filing_title", "filing_type",
    "associated_filing_id", "associated_record_id", "associated_option_code",
    "record_current_status", "current_effective_date", "ferc_order_date",
    "ferc_action_status", "suspend_motion",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EtariffLimits {
    pub xml: XmlLimits,
    pub max_tariffs: usize,
    pub max_records: usize,
    pub max_metadata_bytes: usize,
    pub max_field_bytes: usize,
    pub max_retained_bytes: usize,
    pub max_payload_bytes: usize,
    pub max_total_payload_bytes: usize,
    pub max_rtf_depth: usize,
}
impl Default for EtariffLimits {
    fn default() -> Self {
        Self {
            xml: XmlLimits::default(), max_tariffs: 128, max_records: 100_000,
            max_metadata_bytes: 4096, max_field_bytes: 12 * 1024 * 1024,
            max_retained_bytes: 64 * 1024 * 1024,
            max_payload_bytes: 10 * 1024 * 1024,
            max_total_payload_bytes: 32 * 1024 * 1024, max_rtf_depth: 256,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EtariffResource {
    Tariffs, Records, MetadataBytes, FieldBytes, RetainedBytes,
    PayloadBytes, TotalPayloadBytes, RtfDepth,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EtariffErrorKind {
    Xml(XmlErrorKind), SchemaDrift, MalformedField, InvalidBase64, InvalidRtf,
    MissingIdentity, DuplicateIdentity, ResourceLimit(EtariffResource),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EtariffError {
    pub kind: EtariffErrorKind,
    pub offset: usize,
    pub detail: &'static str,
}
impl EtariffError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self.kind {
            EtariffErrorKind::SchemaDrift => Some(242),
            EtariffErrorKind::MissingIdentity => Some(270),
            EtariffErrorKind::DuplicateIdentity => Some(207),
            _ => None,
        }
    }
}
impl fmt::Display for EtariffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} at byte {}: {}", self.kind, self.offset, self.detail)
    }
}
impl std::error::Error for EtariffError {}

/// Byte coordinates bind to the exact original XML, including namespace
/// prefixes, entity references, CDATA and line endings. They are not offsets
/// into normalized text or into the decoded embedded payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EtariffLocator {
    pub source_sha256: [u8; 32],
    pub element_path: String,
    pub element_range: Range<usize>,
    pub content_range: Range<usize>,
    node_index: usize,
}

/// Nil and empty string are different. `value()` returns XML-decoded text;
/// `EtariffDocument::raw_token` returns the original lexical content.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EtariffField {
    nil: bool,
    value: String,
    locator: EtariffLocator,
}
impl EtariffField {
    pub const fn is_nil(&self) -> bool { self.nil }
    pub fn value(&self) -> Option<&str> { (!self.nil).then_some(self.value.as_str()) }
    pub fn locator(&self) -> &EtariffLocator { &self.locator }
}

/// Signature recognition is separate from the source's numeric content-type
/// code, whose interpretation is versioned by FERC's external code table.
/// An opaque payload is preserved; it is not asserted to be a valid document.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EtariffPayloadKind { Rtf, PdfSignature, Opaque }

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EtariffPayload {
    kind: EtariffPayloadKind,
    bytes: Vec<u8>,
    sha256: [u8; 32],
}
impl EtariffPayload {
    pub const fn kind(&self) -> EtariffPayloadKind { self.kind }
    pub fn bytes(&self) -> &[u8] { &self.bytes }
    pub const fn sha256(&self) -> [u8; 32] { self.sha256 }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EtariffRecord {
    fields: BTreeMap<String, EtariffField>,
    payload: Option<EtariffPayload>,
    locator: EtariffLocator,
    content_sha256: [u8; 32],
}
impl EtariffRecord {
    pub fn field(&self, name: &str) -> Option<&EtariffField> { self.fields.get(name) }
    pub fn fields(&self) -> &BTreeMap<String, EtariffField> { &self.fields }
    pub fn payload(&self) -> Option<&EtariffPayload> { self.payload.as_ref() }
    pub fn locator(&self) -> &EtariffLocator { &self.locator }
    /// Canonical decoded field content and source header metadata, excluding
    /// export creation time. This is a change detector, not an authority hash.
    pub const fn content_sha256(&self) -> [u8; 32] { self.content_sha256 }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EtariffTariff {
    fields: BTreeMap<String, EtariffField>,
    records: Vec<EtariffRecord>,
    locator: EtariffLocator,
}
impl EtariffTariff {
    pub fn field(&self, name: &str) -> Option<&EtariffField> { self.fields.get(name) }
    pub fn fields(&self) -> &BTreeMap<String, EtariffField> { &self.fields }
    pub fn records(&self) -> &[EtariffRecord] { &self.records }
    pub fn locator(&self) -> &EtariffLocator { &self.locator }
    /// This is the export's own company token. It is never completed from a
    /// company name, a neighboring tariff, eCollection or another source.
    pub fn company_id(&self) -> Option<&str> {
        self.field("company_id").and_then(EtariffField::value).filter(|s| !s.trim().is_empty())
    }
    pub fn record_key(&self, record: &EtariffRecord) -> Result<EtariffRecordKey, EtariffError> {
        // A caller cannot pair a record from one tariff with another header.
        if !self.records.iter().any(|candidate| std::ptr::eq(candidate, record)) {
            return Err(error(EtariffErrorKind::MissingIdentity, record.locator.element_range.start,
                "record does not belong to this tariff"));
        }
        record_key(self, record)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EtariffDocument<'a> {
    xml: XmlDocument<'a>,
    source_sha256: [u8; 32],
    tariffs: Vec<EtariffTariff>,
}
impl<'a> EtariffDocument<'a> {
    pub fn source(&self) -> &'a str { self.xml.source() }
    pub const fn source_sha256(&self) -> [u8; 32] { self.source_sha256 }
    pub fn tariffs(&self) -> &[EtariffTariff] { &self.tariffs }
    pub fn record_count(&self) -> usize { self.tariffs.iter().map(|t| t.records.len()).sum() }
    pub fn raw_element(&self, locator: &EtariffLocator) -> Option<&'a str> {
        self.validate_locator(locator).then(|| self.xml.raw(&locator.element_range)).flatten()
    }
    pub fn raw_token(&self, field: &EtariffField) -> Option<&'a str> {
        self.validate_locator(&field.locator).then(|| self.xml.raw(&field.locator.content_range)).flatten()
    }
    fn validate_locator(&self, locator: &EtariffLocator) -> bool {
        locator.source_sha256 == self.source_sha256
            && self.xml.node(locator.node_index).is_some_and(|node| {
                node.range == locator.element_range && node.inner_range == locator.content_range
            })
            && self.xml.element_path(locator.node_index).as_deref() == Some(locator.element_path.as_str())
    }
}

/// An identity uses the exact company, option and displayed version tokens.
/// Integer identifiers have their XML integer value. Version numbers are never
/// sorted to infer an effective order or silently completed to x.y.z.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct EtariffRecordKey {
    pub company_id: String,
    pub tariff_id: i128,
    pub record_id: i128,
    pub option_code: String,
    pub version: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EtariffOccurrence {
    pub source_sha256: [u8; 32],
    pub content_sha256: [u8; 32],
    pub locator: EtariffLocator,
}

/// Missing from a selected export does not prove withdrawal or cancellation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EtariffChange {
    Added { key: EtariffRecordKey, after: EtariffOccurrence },
    Changed { key: EtariffRecordKey, before: EtariffOccurrence, after: EtariffOccurrence },
    AbsentFromExport { key: EtariffRecordKey, before: EtariffOccurrence },
}

#[doc = "fpline-fuzz-entry: etariff_xml"]
pub fn decode_etariff(bytes: &[u8]) -> Result<EtariffDocument<'_>, EtariffError> {
    decode_etariff_with_limits(bytes, EtariffLimits::default())
}

pub fn decode_etariff_with_limits(
    bytes: &[u8], limits: EtariffLimits,
) -> Result<EtariffDocument<'_>, EtariffError> {
    let xml = parse_xml(bytes, limits.xml).map_err(|e| EtariffError {
        kind: EtariffErrorKind::Xml(e.kind), offset: e.offset, detail: e.detail,
    })?;
    let source_sha256 = sha256_bytes(bytes);
    let root = node(&xml, xml.root());
    // The published schema spells `document`; the same guide's Figure 34
    // shows `Document`. Both explicitly documented export spellings work.
    if root.name.namespace != ETARIFF_EXPORT_NAMESPACE
        || !matches!(root.name.local.as_str(), "document" | "Document") {
        return Err(error(EtariffErrorKind::SchemaDrift, root.range.start, "unsupported eTariff export namespace or root"));
    }
    container(root)?;
    let mut budget = EtariffParseAccounting { limits, retained: 0, payload: 0, records: 0 };
    let mut tariffs = Vec::new();
    for &index in &root.children {
        let tariff = node(&xml, index);
        require_name(tariff, "ferc_filing_data")?;
        if tariffs.len() >= limits.max_tariffs {
            return Err(limit(EtariffResource::Tariffs, tariff.range.start));
        }
        tariffs.push(parse_tariff(&xml, index, source_sha256, &mut budget)?);
    }
    if tariffs.is_empty() {
        return Err(error(EtariffErrorKind::SchemaDrift, root.range.start, "export has no ferc_filing_data"));
    }
    Ok(EtariffDocument { xml, source_sha256, tariffs })
}

/// Pure comparison of two decoded exports. Both source documents remain
/// immutable. Duplicated identities refuse comparison even when their values
/// match; all occurrences remain available in the original document.
pub fn diff_etariff_exports(
    before: &EtariffDocument<'_>, after: &EtariffDocument<'_>,
) -> Result<Vec<EtariffChange>, EtariffError> {
    let left = snapshot(before)?;
    let right = snapshot(after)?;
    let mut output = Vec::new();
    let keys: BTreeSet<_> = left.keys().chain(right.keys()).cloned().collect();
    for key in keys {
        match (left.get(&key), right.get(&key)) {
            (Some(a), Some(b)) if a.content_sha256 != b.content_sha256 => output.push(
                EtariffChange::Changed { key, before: a.clone(), after: b.clone() }),
            (Some(a), None) => output.push(EtariffChange::AbsentFromExport { key, before: a.clone() }),
            (None, Some(b)) => output.push(EtariffChange::Added { key, after: b.clone() }),
            _ => {},
        }
    }
    Ok(output)
}

fn snapshot(doc: &EtariffDocument<'_>) -> Result<BTreeMap<EtariffRecordKey, EtariffOccurrence>, EtariffError> {
    let mut output = BTreeMap::new();
    for tariff in &doc.tariffs {
        for record in &tariff.records {
            let key = record_key(tariff, record)?;
            let occurrence = EtariffOccurrence { source_sha256: doc.source_sha256,
                content_sha256: record.content_sha256, locator: record.locator.clone() };
            if output.insert(key, occurrence).is_some() {
                return Err(error(EtariffErrorKind::DuplicateIdentity, record.locator.element_range.start,
                    "duplicate tariff record version/option identity"));
            }
        }
    }
    Ok(output)
}

fn record_key(tariff: &EtariffTariff, record: &EtariffRecord) -> Result<EtariffRecordKey, EtariffError> {
    let offset = record.locator.element_range.start;
    let required = |fields: &BTreeMap<String, EtariffField>, name| -> Result<String, EtariffError> {
        fields.get(name).and_then(EtariffField::value).filter(|s| !s.trim().is_empty())
            .map(str::to_owned).ok_or_else(|| error(EtariffErrorKind::MissingIdentity, offset,
                "nil, absent or blank record identity"))
    };
    let company_id = required(&tariff.fields, "company_id")?;
    let tariff_id = integer(&required(&tariff.fields, "tariff_id")?, offset)?;
    let record_id = integer(&required(&record.fields, "record_id")?, offset)?;
    if tariff_id <= 0 || record_id <= 0 {
        return Err(error(EtariffErrorKind::MissingIdentity, offset, "record identity requires positive identifiers"));
    }
    Ok(EtariffRecordKey { company_id, tariff_id, record_id,
        option_code: required(&record.fields, "option_code")?,
        version: required(&record.fields, "record_version_num")? })
}

struct EtariffParseAccounting { limits: EtariffLimits, retained: usize, payload: usize, records: usize }
impl EtariffParseAccounting {
    fn retain(&mut self, bytes: usize, offset: usize) -> Result<(), EtariffError> {
        self.retained = self.retained.checked_add(bytes).filter(|&n| n <= self.limits.max_retained_bytes)
            .ok_or_else(|| limit(EtariffResource::RetainedBytes, offset))?;
        Ok(())
    }
}

fn parse_tariff(
    xml: &XmlDocument<'_>, index: usize, digest: [u8; 32], budget: &mut EtariffParseAccounting,
) -> Result<EtariffTariff, EtariffError> {
    let parent = node(xml, index);
    container(parent)?;
    let mut fields = BTreeMap::new();
    let mut record_nodes = Vec::new();
    let mut previous = None;
    for &child in &parent.children {
        let current = node(xml, child);
        if current.name.namespace == ETARIFF_EXPORT_NAMESPACE && current.name.local == "record_data" {
            if budget.records >= budget.limits.max_records {
                return Err(limit(EtariffResource::Records, current.range.start));
            }
            budget.records += 1;
            record_nodes.push(child);
            continue;
        }
        if !record_nodes.is_empty() {
            return Err(error(EtariffErrorKind::SchemaDrift, current.range.start, "header field after record_data"));
        }
        parse_field(xml, child, HEADER_FIELDS, &mut previous, &mut fields, digest, budget)?;
    }
    // A missing company token is deliberately retained as unavailable. It
    // cannot participate in a keyed diff; no identifier is borrowed elsewhere.
    for &name in HEADER_FIELDS {
        if name != "company_id" && !fields.contains_key(name) {
            return Err(error(EtariffErrorKind::SchemaDrift, parent.range.start, "missing export header field"));
        }
    }
    let version = fields.get("export_schema_version").and_then(EtariffField::value);
    if !matches!(version, Some("1" | "1.0")) {
        return Err(error(EtariffErrorKind::SchemaDrift, parent.range.start, "unqualified export schema version"));
    }
    let source_schema = fields.get("schema_version").and_then(EtariffField::value);
    if !matches!(source_schema, Some("1" | "1.0" | "2" | "2.0")) {
        return Err(error(EtariffErrorKind::SchemaDrift, parent.range.start, "unqualified filing schema version"));
    }
    let header_digest = fields_digest(&fields, None, true);
    let mut records = Vec::with_capacity(record_nodes.len());
    for record in record_nodes {
        records.push(parse_record(xml, record, digest, header_digest, budget)?);
    }
    Ok(EtariffTariff { fields, records, locator: locator(xml, index, digest, budget)? })
}

fn parse_record(
    xml: &XmlDocument<'_>, index: usize, digest: [u8; 32], header_digest: [u8; 32], budget: &mut EtariffParseAccounting,
) -> Result<EtariffRecord, EtariffError> {
    let parent = node(xml, index);
    container(parent)?;
    let mut fields = BTreeMap::new();
    let mut previous = None;
    for &child in &parent.children {
        parse_field(xml, child, RECORD_FIELDS, &mut previous, &mut fields, digest, budget)?;
    }
    if RECORD_FIELDS.iter().any(|name| !fields.contains_key(*name)) {
        return Err(error(EtariffErrorKind::SchemaDrift, parent.range.start, "missing export record field"));
    }
    let payload = match fields.get("record_binary_data").and_then(EtariffField::value) {
        None => None,
        Some(text) => {
            let offset = fields["record_binary_data"].locator.content_range.start;
            let bytes = decode_base64(text, offset, budget)?;
            let kind = if bytes.starts_with(b"{\\rtf") {
                validate_rtf(&bytes, offset, budget.limits.max_rtf_depth)?;
                EtariffPayloadKind::Rtf
            } else if bytes.starts_with(b"%PDF-") {
                EtariffPayloadKind::PdfSignature
            } else { EtariffPayloadKind::Opaque };
            Some(EtariffPayload { kind, sha256: sha256_bytes(&bytes), bytes })
        }
    };
    let content_sha256 = fields_digest(&fields, Some(header_digest), false);
    Ok(EtariffRecord { fields, payload, content_sha256, locator: locator(xml, index, digest, budget)? })
}

fn parse_field(
    xml: &XmlDocument<'_>, index: usize, allowed: &[&str], previous: &mut Option<usize>,
    fields: &mut BTreeMap<String, EtariffField>, digest: [u8; 32], budget: &mut EtariffParseAccounting,
) -> Result<(), EtariffError> {
    let current = node(xml, index);
    let position = allowed.iter().position(|&name| current.name.local == name)
        .filter(|_| current.name.namespace == ETARIFF_EXPORT_NAMESPACE)
        .ok_or_else(|| error(EtariffErrorKind::SchemaDrift, current.range.start, "unknown export field or namespace"))?;
    if previous.is_some_and(|old| old >= position) {
        return Err(error(EtariffErrorKind::SchemaDrift, current.range.start, "duplicate or out-of-order export field"));
    }
    *previous = Some(position);
    if !current.children.is_empty() {
        return Err(error(EtariffErrorKind::MalformedField, current.range.start, "export field contains child elements"));
    }
    let mut nil = false;
    for attribute in &current.attributes {
        if attribute.name.namespace != XSI || attribute.name.local != "nil" {
            return Err(error(EtariffErrorKind::SchemaDrift, attribute.range.start, "unknown export field attribute"));
        }
        nil = match attribute.value.trim_matches(xml_space) {
            "true" | "1" => true, "false" | "0" => false,
            _ => return Err(error(EtariffErrorKind::MalformedField, attribute.range.start, "invalid xsi:nil")),
        };
    }
    let text_len = current.content.iter().filter_map(|content| match content {
        XmlContent::Text { value, .. } => Some(value.len()), _ => None,
    }).try_fold(0usize, usize::checked_add).ok_or_else(|| limit(EtariffResource::FieldBytes, current.range.start))?;
    let large = matches!(current.name.local.as_str(), "record_plain_text" | "record_binary_data");
    let bound = if large { budget.limits.max_field_bytes } else { budget.limits.max_metadata_bytes };
    if text_len > bound {
        return Err(limit(if large { EtariffResource::FieldBytes } else { EtariffResource::MetadataBytes }, current.range.start));
    }
    budget.retain(text_len + current.name.local.len(), current.range.start)?;
    let value = xml.text_content(index).map_err(|e| EtariffError {
        kind: EtariffErrorKind::Xml(e.kind), offset: e.offset, detail: e.detail,
    })?;
    if nil && !value.is_empty() {
        return Err(error(EtariffErrorKind::MalformedField, current.range.start, "nil export field has text"));
    }
    if !nil { validate_field(&current.name.local, &value, current.range.start)?; }
    let location = locator(xml, index, digest, budget)?;
    fields.insert(current.name.local.clone(), EtariffField { nil, value, locator: location });
    Ok(())
}

fn validate_field(name: &str, value: &str, offset: usize) -> Result<(), EtariffError> {
    match name {
        "tariff_id" | "record_id" | "collation_value" | "record_parent_id" | "priority_order"
        | "record_content_type_code" | "filing_id" | "filing_type" | "associated_filing_id"
        | "associated_record_id" => { integer(value, offset)?; }
        "proposed_effective_date" | "current_effective_date" | "ferc_order_date" => date(value, offset)?,
        "tariff_export_date" => date_time(value, offset)?,
        _ => {},
    }
    Ok(())
}

fn integer(value: &str, offset: usize) -> Result<i128, EtariffError> {
    let value = value.trim_matches(xml_space);
    let digits = value.strip_prefix(['+', '-']).unwrap_or(value);
    if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return Err(error(EtariffErrorKind::MalformedField, offset, "invalid XML integer token"));
    }
    value.parse::<i128>().map_err(|_| error(EtariffErrorKind::MalformedField, offset, "XML integer outside supported i128 domain"))
}

fn date(value: &str, offset: usize) -> Result<(), EtariffError> {
    let value = value.trim_matches(xml_space);
    let fail = || error(EtariffErrorKind::MalformedField, offset, "invalid export date");
    if !value.is_ascii() || value.len() < 10 { return Err(fail()); }
    value[..10].parse::<CivilDate>().map_err(|_| fail())?;
    timezone(&value[10..]).ok_or_else(fail)?;
    Ok(())
}

fn date_time(value: &str, offset: usize) -> Result<(), EtariffError> {
    let value = value.trim_matches(xml_space);
    let fail = || error(EtariffErrorKind::MalformedField, offset, "invalid export creation date-time");
    if !value.is_ascii() || value.len() < 16 || value.as_bytes()[10] != b'T' { return Err(fail()); }
    let day = value[..10].parse::<CivilDate>().map_err(|_| fail())?;
    let bytes = value.as_bytes();
    let two = |i: usize| -> Option<u8> {
        let pair = bytes.get(i..i + 2)?;
        if !pair.iter().all(u8::is_ascii_digit) { return None; }
        Some((pair[0] - b'0') * 10 + pair[1] - b'0')
    };
    let hour = two(11).ok_or_else(fail)?;
    let minute = two(14).ok_or_else(fail)?;
    if bytes[13] != b':' || hour > 24 || minute > 59 { return Err(fail()); }
    let mut end = 16;
    let mut second = 0;
    if bytes.get(end) == Some(&b':') {
        second = two(end + 1).ok_or_else(fail)?;
        if second > 59 { return Err(fail()); }
        end += 3;
    }
    let mut nonzero_fraction = false;
    if bytes.get(end) == Some(&b'.') {
        // Fractional seconds need an actual seconds component.
        if end == 16 { return Err(fail()); }
        end += 1;
        let start = end;
        while bytes.get(end).is_some_and(u8::is_ascii_digit) {
            nonzero_fraction |= bytes[end] != b'0'; end += 1;
        }
        if start == end { return Err(fail()); }
    }
    if hour == 24 && (minute != 0 || second != 0 || nonzero_fraction || day.checked_add_days(1).is_err()) {
        return Err(fail());
    }
    timezone(&value[end..]).ok_or_else(fail)?;
    Ok(())
}

fn timezone(value: &str) -> Option<()> {
    if value.is_empty() || value == "Z" { return Some(()); }
    let b = value.as_bytes();
    if b.len() != 6 || !matches!(b[0], b'+' | b'-') || b[3] != b':'
        || ![b[1], b[2], b[4], b[5]].iter().all(u8::is_ascii_digit) { return None; }
    let h = (b[1] - b'0') * 10 + b[2] - b'0';
    let m = (b[4] - b'0') * 10 + b[5] - b'0';
    (h <= 14 && m < 60 && (h != 14 || m == 0)).then_some(())
}

fn container(node: &XmlNode) -> Result<(), EtariffError> {
    for attr in &node.attributes {
        // Schema locations are inert hints; the reader never dereferences them.
        if attr.name.namespace != XSI || attr.name.local != "schemaLocation" {
            return Err(error(EtariffErrorKind::SchemaDrift, attr.range.start, "unknown export container attribute"));
        }
    }
    if node.content.iter().any(|content| matches!(content,
        XmlContent::Text { value, .. } if !value.chars().all(xml_space))) {
        return Err(error(EtariffErrorKind::MalformedField, node.range.start, "text outside export fields"));
    }
    Ok(())
}

fn require_name(node: &XmlNode, name: &str) -> Result<(), EtariffError> {
    if node.name.namespace != ETARIFF_EXPORT_NAMESPACE || node.name.local != name {
        return Err(error(EtariffErrorKind::SchemaDrift, node.range.start, "unexpected export element"));
    }
    Ok(())
}

fn locator(xml: &XmlDocument<'_>, index: usize, digest: [u8; 32], budget: &mut EtariffParseAccounting) -> Result<EtariffLocator, EtariffError> {
    let node = node(xml, index);
    let path = xml.element_path(index).ok_or_else(|| error(EtariffErrorKind::MalformedField, node.range.start, "unresolvable element path"))?;
    budget.retain(path.len(), node.range.start)?;
    Ok(EtariffLocator { source_sha256: digest, element_path: path, element_range: node.range.clone(),
        content_range: node.inner_range.clone(), node_index: index })
}

fn fields_digest(fields: &BTreeMap<String, EtariffField>, header: Option<[u8; 32]>, skip_export_time: bool) -> [u8; 32] {
    let mut bytes = b"fpline.etariff-export-fields/1\0".to_vec();
    bytes.push(u8::from(header.is_some()));
    if let Some(header) = header { bytes.extend_from_slice(&header); }
    for (name, field) in fields {
        if skip_export_time && name == "tariff_export_date" { continue; }
        put_text(&mut bytes, name); bytes.push(u8::from(field.nil)); put_text(&mut bytes, &field.value);
    }
    sha256_bytes(&bytes)
}
fn put_text(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(&(text.len() as u64).to_be_bytes()); out.extend_from_slice(text.as_bytes());
}

fn decode_base64(text: &str, offset: usize, budget: &mut EtariffParseAccounting) -> Result<Vec<u8>, EtariffError> {
    let fail = || error(EtariffErrorKind::InvalidBase64, offset, "invalid base64 payload");
    let count = text.bytes().filter(|&b| !byte_space(b)).count();
    if !count.is_multiple_of(4) { return Err(fail()); }
    let upper = (count / 4).checked_mul(3).ok_or_else(|| limit(EtariffResource::PayloadBytes, offset))?;
    // Account for padding before allocation, including exact limit boundaries.
    let padding = text.bytes().rev().filter(|&b| !byte_space(b)).take_while(|&b| b == b'=').count();
    if padding > 2 || padding > upper { return Err(fail()); }
    let expected = upper - padding;
    if expected > budget.limits.max_payload_bytes { return Err(limit(EtariffResource::PayloadBytes, offset)); }
    budget.payload = budget.payload.checked_add(expected).filter(|&n| n <= budget.limits.max_total_payload_bytes)
        .ok_or_else(|| limit(EtariffResource::TotalPayloadBytes, offset))?;
    let mut output = Vec::with_capacity(expected);
    let mut quartet = [0u8; 4];
    let mut used = 0;
    let mut completed = 0;
    for byte in text.bytes().filter(|&b| !byte_space(b)) {
        quartet[used] = byte; used += 1;
        if used != 4 { continue; }
        completed += 4; used = 0;
        let a = base64_value(quartet[0]).ok_or_else(fail)?;
        let b = base64_value(quartet[1]).ok_or_else(fail)?;
        output.push((a << 2) | (b >> 4));
        if quartet[2] == b'=' {
            if quartet[3] != b'=' || completed != count || b & 15 != 0 { return Err(fail()); }
        } else {
            let c = base64_value(quartet[2]).ok_or_else(fail)?;
            output.push((b << 4) | (c >> 2));
            if quartet[3] == b'=' {
                if completed != count || c & 3 != 0 { return Err(fail()); }
            } else {
                let d = base64_value(quartet[3]).ok_or_else(fail)?;
                output.push((c << 6) | d);
            }
        }
    }
    if output.len() != expected { return Err(fail()); }
    Ok(output)
}
fn base64_value(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'), b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52), b'+' => Some(62), b'/' => Some(63), _ => None,
    }
}

/// Structural RTF 1 validation only: balanced groups, escaped delimiters,
/// hexadecimal escapes and exact `binN` spans. It neither extracts visible
/// text nor interprets fields, objects, destinations or embedded links.
fn validate_rtf(bytes: &[u8], offset: usize, max_depth: usize) -> Result<(), EtariffError> {
    let fail = || error(EtariffErrorKind::InvalidRtf, offset, "malformed RTF structure");
    if !bytes.starts_with(b"{\\rtf1")
        || bytes.get(6).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'-') { return Err(fail()); }
    let mut index = 0;
    let mut depth = 0usize;
    let mut finished = false;
    while index < bytes.len() {
        let byte = bytes[index];
        if finished {
            if !byte_space(byte) { return Err(fail()); }
            index += 1; continue;
        }
        match byte {
            b'{' => {
                depth += 1;
                if depth > max_depth { return Err(limit(EtariffResource::RtfDepth, offset)); }
                index += 1;
            }
            b'}' => {
                depth = depth.checked_sub(1).ok_or_else(fail)?;
                index += 1; finished = depth == 0;
            }
            b'\\' => {
                index += 1;
                let next = *bytes.get(index).ok_or_else(fail)?;
                if next == b'\'' {
                    let hex = bytes.get(index + 1..index + 3).ok_or_else(fail)?;
                    if !hex.iter().all(u8::is_ascii_hexdigit) { return Err(fail()); }
                    index += 3;
                } else if next.is_ascii_alphabetic() {
                    let start = index;
                    while bytes.get(index).is_some_and(u8::is_ascii_alphabetic) { index += 1; }
                    let binary = &bytes[start..index] == b"bin";
                    let negative = bytes.get(index) == Some(&b'-');
                    if negative { index += 1; }
                    let number_start = index;
                    let mut number = 0usize;
                    while bytes.get(index).is_some_and(u8::is_ascii_digit) {
                        if binary {
                            number = number.checked_mul(10).and_then(|v| v.checked_add(usize::from(bytes[index] - b'0')))
                                .ok_or_else(fail)?;
                        }
                        index += 1;
                    }
                    if negative && number_start == index { return Err(fail()); }
                    let has_number = index > number_start;
                    if bytes.get(index) == Some(&b' ') { index += 1; }
                    if binary {
                        if negative || !has_number { return Err(fail()); }
                        index = index.checked_add(number).filter(|&n| n <= bytes.len()).ok_or_else(fail)?;
                    }
                } else {
                    // RTF control symbols (including escaped braces/backslash)
                    // consume exactly their next byte and do not alter depth.
                    index += 1;
                }
            }
            _ => { index += 1; },
        }
    }
    if depth != 0 || !finished { return Err(fail()); }
    Ok(())
}

fn node<'d>(xml: &'d XmlDocument<'_>, index: usize) -> &'d XmlNode {
    // Indices originate exclusively from this parser's immutable XML tree.
    &xml.nodes()[index]
}
fn xml_space(c: char) -> bool { matches!(c, ' ' | '\t' | '\r' | '\n') }
fn byte_space(b: u8) -> bool { matches!(b, b' ' | b'\t' | b'\r' | b'\n') }
fn error(kind: EtariffErrorKind, offset: usize, detail: &'static str) -> EtariffError { EtariffError { kind, offset, detail } }
fn limit(resource: EtariffResource, offset: usize) -> EtariffError {
    error(EtariffErrorKind::ResourceLimit(resource), offset, "eTariff resource limit")
}
