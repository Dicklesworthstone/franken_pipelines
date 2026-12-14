//! Resolve archived filing coordinates against the original bytes (BD-099).
//! This verifies the physical observation, independently of the mapping. A
//! complete semantic re-extraction still requires the pinned mapping and taxonomy.
use super::*;
use fpline_claim::{FilingFactView, FilingValueView};
use fpline_xbrl::{
    dbf::{DbfTable, DbfValue, decode_dbf},
    sha256::sha256_bytes,
    xml::{XmlDocument, XmlLimits, parse_xml},
};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum TraceError {
    SchemaDrift,
    NoProvenanceChain,
    ReparseMismatch,
}
impl TraceError {
    pub fn refusal(self) -> (u16, &'static str) {
        match self {
            Self::SchemaDrift => (242, "SchemaDrift"),
            Self::NoProvenanceChain => (246, "NoProvenanceChain"),
            Self::ReparseMismatch => (247, "ReparseMismatch"),
        }
    }
}

enum Document<'a> {
    Xml(XmlDocument<'a>),
    Dbf(DbfTable<'a>),
}

/// Parse once per raw object. The stored coordinates cannot choose new bytes.
pub struct SourceTrace<'a> {
    digest: [u8; 32],
    document: Document<'a>,
}

impl<'a> SourceTrace<'a> {
    pub fn open(raw: &'a [u8], provenance: &ExtractionProvenance) -> Result<Self, TraceError> {
        let digest = sha256_bytes(raw);
        if &digest != provenance.source_sha256.as_bytes() {
            return Err(TraceError::NoProvenanceChain);
        }
        let document = match &provenance.coordinate {
            ExtractionCoordinate::Xbrl { .. } => {
                Document::Xml(parse_xml(raw, XmlLimits::default()).map_err(|_| TraceError::ReparseMismatch)?)
            }
            ExtractionCoordinate::Dbf {
                memo_sha256: None, ..
            } => Document::Dbf(decode_dbf(raw, None).map_err(|_| TraceError::ReparseMismatch)?),
            // A DBF handle alone is insufficient evidence for a companion memo file.
            ExtractionCoordinate::Dbf { .. } => return Err(TraceError::NoProvenanceChain),
        };
        Ok(Self { digest, document })
    }

    pub fn verify(&self, fact: &FilingFactView, p: &ExtractionProvenance) -> Result<(), TraceError> {
        use TraceError::{NoProvenanceChain, ReparseMismatch, SchemaDrift};
        if &self.digest != p.source_sha256.as_bytes() || p.source_sha256 != fact.source_sha256() {
            return Err(NoProvenanceChain);
        }
        let (parser, version) = match &p.coordinate {
            ExtractionCoordinate::Xbrl { .. } => {
                if p.mapping_effective_on.is_none() {
                    return Err(SchemaDrift);
                }
                let version = match fact.value() {
                    // Only numeric blanks moved to profile 4. Date and text
                    // blanks keep their original mapping profiles.
                    FilingValueView::Nil { reason }
                        if reason.as_str() == XBRL_BLANK_REASON
                            && p.parser.parser_version.as_str().starts_with("4.") =>
                    {
                        "4"
                    }
                    FilingValueView::Text(_) => "3",
                    // A nil on a textual mapping retains its language-aware profile.
                    FilingValueView::Nil { .. } if p.parser.parser_version.as_str().starts_with("3.") => "3",
                    _ => FILING_PARSER_VERSION,
                };
                (FILING_PARSER_ID, version)
            }
            ExtractionCoordinate::Dbf { .. } => {
                if p.mapping_effective_on.is_some() {
                    return Err(SchemaDrift);
                }
                (DBF_SCHEDULE_PARSER_ID, DBF_SCHEDULE_PARSER_VERSION)
            }
        };
        if p.respondent_authority.is_none()
            || fact.extraction() != &p.parser
            || parser_binding(
                parser,
                version,
                p.mapping_sha256,
                p.period_convention,
                p.respondent_authority,
                p.mapping_effective_on,
            )
            .map_err(|_| SchemaDrift)?
                != p.parser
        {
            return Err(SchemaDrift);
        }
        let cell = &fact.key().cell;
        if cell.form != p.address.form {
            return Err(ReparseMismatch);
        }
        match (&self.document, &p.coordinate) {
            (
                Document::Xml(xml),
                ExtractionCoordinate::Xbrl {
                    locator,
                    context,
                    unit_ref,
                    decimals,
                    precision,
                },
            ) => {
                let node = xml.node(locator.node_index).ok_or(NoProvenanceChain)?;
                if self.digest != locator.document_sha256
                    || node.range != locator.byte_range
                    || xml.element_path(locator.node_index).as_ref() != Some(&locator.element_path)
                {
                    return Err(NoProvenanceChain);
                }
                let (concept, id) = match &cell.locator {
                    FilingLocator::Xbrl { element, context, .. }
                    | FilingLocator::XbrlText { element, context, .. } => (element, context),
                    _ => return Err(ReparseMismatch),
                };
                let attr = |k: &str| node.attribute("", k).map(|a| a.value.as_str());
                fn trim(v: &str) -> &str {
                    v.trim_matches([' ', '\t', '\r', '\n'])
                }
                let nil = match node
                    .attribute("http://www.w3.org/2001/XMLSchema-instance", "nil")
                    .map(|a| a.value.trim())
                {
                    Some("true" | "1") => true,
                    Some("false" | "0") | None => false,
                    _ => return Err(ReparseMismatch),
                };
                if concept.namespace != node.name.namespace
                    || concept.local_name != node.name.local
                    || id != context
                    || attr("contextRef").map(trim) != Some(context.as_str())
                    || attr("unitRef").map(trim) != unit_ref.as_deref()
                    || attr("decimals") != decimals.as_deref()
                    || attr("precision") != precision.as_deref()
                    || nil
                        != matches!(fact.value(), FilingValueView::Nil { reason } if reason.as_str() == "xsi-nil")
                    || xml.raw(&node.inner_range) != Some(fact.raw_token())
                {
                    return Err(ReparseMismatch);
                }
            }
            (
                Document::Dbf(data),
                ExtractionCoordinate::Dbf {
                    record_index,
                    record_byte_range,
                    field_index,
                    field_name,
                    byte_range,
                    declared_decimal_count,
                    memo_sha256: None,
                    ..
                },
            ) => {
                let row = data.record(*record_index).ok_or(NoProvenanceChain)?;
                let field = data.fields().get(*field_index).ok_or(NoProvenanceChain)?;
                let value = row
                    .cell(*field_index)
                    .map_err(|_| ReparseMismatch)?
                    .ok_or(NoProvenanceChain)?;
                if row.deleted()
                    || *record_byte_range != (row.byte_offset()..row.byte_offset() + row.raw_bytes().len())
                    || *byte_range != (value.byte_offset..value.byte_offset + value.raw.len())
                {
                    return Err(NoProvenanceChain);
                }
                if field.name != field_name
                    || field.decimal_count != *declared_decimal_count
                    || value.raw != fact.raw_token().as_bytes()
                    || matches!(value.value, DbfValue::BlankNumeric)
                        != matches!(fact.value(), FilingValueView::Nil { reason } if reason.as_str() == DBF_BLANK_REASON)
                    || !matches!(&cell.locator, FilingLocator::PageLine { page, line, column }
                        if page == &p.address.page && line == &p.address.line && column.as_ref() == Some(&p.address.column))
                {
                    return Err(ReparseMismatch);
                }
            }
            _ => return Err(NoProvenanceChain),
        }
        Ok(())
    }
}
