//! Pure, bounded schedule extraction from source bytes and an exact concept map.
//!
//! Extraction is not source admission. It does not authenticate the issuer,
//! establish publication time, qualify a mapping, or turn reported values into
//! measured evidence. Every decoded observation survives in the immutable source
//! document; unmapped and ineligible observations have explicit dispositions.
use crate::lexical::{DateSupport, Decimal, parse_decimal, parse_duration_hours, parse_peak_dates};
use crate::mapping::{ConceptMap, DimensionContainer, DimensionMatch, MappingRule, ValueTransform};
use fpline_claim::FilingForm;
use fpline_time::CivilDate;
use fpline_xbrl::sha256::sha256_bytes;
use fpline_xbrl::taxonomy::{PeriodType, TaxonomySet};
use fpline_xbrl::xbrl::{ContextMember, DuplicateStatus, UnitMeasures, XbrlContext, XbrlDocument, XbrlError, XbrlErrorKind, XbrlFact, XbrlLimits, XbrlPeriod, XbrlValue};
use fpline_xbrl::xml::ExpandedName;
use fpline_xbrl::decode_xbrl_with_limits;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const FILING_PARSER_ID: &str = "fpline-filing.xbrl";
pub const FILING_PARSER_VERSION: &str = "1";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExtractionRequest {
    pub form: FilingForm,
    /// Exact entity identity expected from the admitted filing metadata.
    pub entity_scheme: String,
    pub entity_identifier: String,
    /// The source-owner's effective mapping coordinate. This does not establish
    /// publication evidence; the caller must bind it at admission.
    pub effective_on: CivilDate,
    /// Explicit exact contexts for current/prior/other columns. End-date and
    /// timezone semantics are preserved here, not guessed as UTC instants.
    pub periods: BTreeMap<String, XbrlPeriod>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExtractionLimits {
    pub xbrl: XbrlLimits,
    pub max_rows: usize,
    pub max_comparisons: usize,
    pub max_value_bytes: usize,
    pub max_retained_value_bytes: usize,
}
impl Default for ExtractionLimits {
    fn default() -> Self {
        Self { xbrl: XbrlLimits::default(), max_rows: 100_000, max_comparisons: 2_000_000, max_value_bytes: 1024 * 1024, max_retained_value_bytes: 32 * 1024 * 1024 }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ExtractionError {
    SourceDigestMismatch,
    SchemaDrift(&'static str),
    IdentityMismatch,
    InvalidRequest(&'static str),
    Decode(XbrlError),
    ResourceLimit(&'static str),
}
impl ExtractionError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::SourceDigestMismatch => Some(247),
            Self::SchemaDrift(_) => Some(242),
            Self::Decode(XbrlError { kind: XbrlErrorKind::UnknownTaxonomy(_) | XbrlErrorKind::UnknownConcept, .. }) => Some(242),
            _ => None,
        }
    }
}
impl fmt::Display for ExtractionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "filing extraction: {self:?}") }
}
impl std::error::Error for ExtractionError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MappedValue {
    Decimal(Decimal),
    DurationHours(Decimal),
    DateSupport(DateSupport),
    Text(String),
    Nil,
    Blank,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CellStatus { Present, Absent, NotCollected }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExtractionIssueKind {
    Duplicate(DuplicateStatus),
    UndeclaredUnit,
    DatatypeMismatch,
    UnsupportedFact,
    InvalidValue,
    AmbiguousMapping,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExtractionIssue {
    pub kind: ExtractionIssueKind,
    pub detail: &'static str,
}
impl ExtractionIssue {
    pub const fn refusal_code(&self) -> u16 {
        match self.kind {
            ExtractionIssueKind::Duplicate(_) => 207,
            ExtractionIssueKind::UndeclaredUnit => 184,
            ExtractionIssueKind::DatatypeMismatch | ExtractionIssueKind::AmbiguousMapping => 242,
            ExtractionIssueKind::UnsupportedFact | ExtractionIssueKind::InvalidValue => 270,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExtractionUseError { pub refusal_code: u16, pub detail: &'static str }
impl fmt::Display for ExtractionUseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "FPLINE-REF-{}: {}", self.refusal_code, self.detail) }
}
impl std::error::Error for ExtractionUseError {}

/// Indices point into the same batch's immutable decoded document. Admission
/// selects this object by batch, rule id and occurrence, never by caller-created
/// indices or a row cloned from another batch.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExtractedFact {
    fact_index: usize,
    context_index: usize,
    value: Option<MappedValue>,
    issues: Vec<ExtractionIssue>,
}
impl ExtractedFact {
    pub const fn fact_index(&self) -> usize { self.fact_index }
    pub const fn context_index(&self) -> usize { self.context_index }
    pub fn value(&self) -> Option<&MappedValue> { self.value.as_ref() }
    pub fn issues(&self) -> &[ExtractionIssue] { &self.issues }
    pub fn require_usable(&self) -> Result<&MappedValue, ExtractionUseError> {
        if let Some(issue) = self.issues.first() {
            return Err(ExtractionUseError { refusal_code: issue.refusal_code(), detail: issue.detail });
        }
        match self.value.as_ref() {
            Some(MappedValue::Blank) | None => Err(ExtractionUseError { refusal_code: 270, detail: "FilingIncomplete: blank or unavailable cell is not a numerical zero" }),
            Some(value) => Ok(value),
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MappedCell {
    rule_id: String,
    status: CellStatus,
    facts: Vec<ExtractedFact>,
}
impl MappedCell {
    pub fn rule_id(&self) -> &str { &self.rule_id }
    pub const fn status(&self) -> CellStatus { self.status }
    pub fn facts(&self) -> &[ExtractedFact] { &self.facts }
    pub fn require_present(&self) -> Result<&[ExtractedFact], ExtractionUseError> {
        match self.status {
            CellStatus::NotCollected => Err(ExtractionUseError { refusal_code: 250, detail: "UnaskedAsZero: the form does not collect this cell" }),
            CellStatus::Absent => Err(ExtractionUseError { refusal_code: 270, detail: "FilingIncomplete: requested cell is absent" }),
            CellStatus::Present => Ok(&self.facts),
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnmappedReason {
    UnmappedConcept,
    OutsideRequestedPeriod,
    OutsideRequestedDimensions,
    UnsupportedContext,
    Tuple,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnmappedFact { pub fact_index: usize, pub reason: UnmappedReason }
impl UnmappedFact {
    pub const fn refusal_code(&self) -> u16 {
        match self.reason { UnmappedReason::UnmappedConcept => 242, _ => 270 }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExtractionBatch<'a> {
    document: XbrlDocument<'a>,
    mapping: ConceptMap,
    request: ExtractionRequest,
    cells: Vec<MappedCell>,
    unmapped: Vec<UnmappedFact>,
}
impl<'a> ExtractionBatch<'a> {
    pub fn document(&self) -> &XbrlDocument<'a> { &self.document }
    pub fn mapping(&self) -> &ConceptMap { &self.mapping }
    pub fn request(&self) -> &ExtractionRequest { &self.request }
    pub fn source_sha256(&self) -> [u8; 32] { self.document.document_sha256() }
    pub fn cells(&self) -> &[MappedCell] { &self.cells }
    pub fn cell(&self, rule_id: &str) -> Option<&MappedCell> {
        self.cells.binary_search_by(|c| c.rule_id.as_str().cmp(rule_id)).ok().map(|i| &self.cells[i])
    }
    pub fn unmapped(&self) -> &[UnmappedFact] { &self.unmapped }
    /// Completeness is relative to the map's explicitly required cells. Other
    /// source concepts remain separately quarantined; this is no full-form gate.
    pub fn require_complete(&self) -> Result<(), ExtractionUseError> {
        for cell in &self.cells {
            let rule = self.mapping.rule(&cell.rule_id).ok_or(ExtractionUseError { refusal_code: 242, detail: "mapping identity is absent" })?;
            if rule.required() {
                for fact in cell.require_present()? { fact.require_usable()?; }
            }
        }
        Ok(())
    }
    /// Reparse comparison includes the exact document, source locator, map pin,
    /// request, all values, exclusions and diagnostics; it is never a golden.
    pub fn verify_reparse(&self, other: &Self) -> Result<(), ExtractionUseError> {
        if self == other { Ok(()) } else { Err(ExtractionUseError { refusal_code: 247, detail: "ReparseMismatch: extraction records differ" }) }
    }
}

pub fn extract_xbrl<'a>(
    bytes: &'a [u8], expected_source_sha256: [u8; 32], taxonomy: &TaxonomySet<'_>,
    mapping: &ConceptMap, request: &ExtractionRequest,
) -> Result<ExtractionBatch<'a>, ExtractionError> {
    extract_xbrl_with_limits(bytes, expected_source_sha256, taxonomy, mapping, request, ExtractionLimits::default())
}

pub fn extract_xbrl_with_limits<'a>(
    bytes: &'a [u8], expected_source_sha256: [u8; 32], taxonomy: &TaxonomySet<'_>,
    mapping: &ConceptMap, request: &ExtractionRequest, limits: ExtractionLimits,
) -> Result<ExtractionBatch<'a>, ExtractionError> {
    validate_request(request, mapping)?;
    if bytes.len() > limits.xbrl.xml.max_input_bytes { return Err(ExtractionError::ResourceLimit("input bytes")); }
    if sha256_bytes(bytes) != expected_source_sha256 { return Err(ExtractionError::SourceDigestMismatch); }
    let pin = mapping.pin();
    let package = taxonomy.resolve(&pin.entrypoint).map_err(|_| ExtractionError::SchemaDrift("mapped taxonomy entrypoint is unavailable"))?;
    if package.package_id != pin.package_id || package.version != pin.version
        || package.package_sha256 != pin.package_sha256 || package.entrypoint_sha256 != pin.entrypoint_sha256 {
        return Err(ExtractionError::SchemaDrift("mapped taxonomy package or entrypoint pin changed"));
    }
    let selected: Vec<_> = mapping.rules().iter().filter(|r| r.address().form == request.form).collect();
    if selected.is_empty() { return Err(ExtractionError::InvalidRequest("map has no rows for this form")); }
    let mut by_concept: BTreeMap<ExpandedName, Vec<usize>> = BTreeMap::new();
    let mut cells = Vec::with_capacity(selected.len());
    for (i, rule) in selected.iter().enumerate() {
        if let Some(name) = rule.concept() {
            let declaration = package.concept(name).ok_or(ExtractionError::SchemaDrift("mapped concept is absent from the pinned taxonomy"))?;
            if declaration.abstract_ || declaration.type_name.as_ref() != rule.declared_type() {
                return Err(ExtractionError::SchemaDrift("mapped concept declaration or datatype changed"));
            }
            for dimension in rule.dimensions() {
                let target = match &dimension.value {
                    DimensionMatch::Explicit(member) => member,
                    DimensionMatch::Typed { domain, .. } => domain,
                };
                if package.concept(&dimension.axis).is_none() || package.concept(target).is_none() {
                    return Err(ExtractionError::SchemaDrift("mapped dimension axis, member or typed domain is absent from the pinned taxonomy"));
                }
            }
            if let Some(kind) = declaration.period_type {
                let period = &request.periods[rule.period()];
                if !matches!((kind, period), (PeriodType::Instant, XbrlPeriod::Instant(_)) | (PeriodType::Duration, XbrlPeriod::Duration { .. })) {
                    return Err(ExtractionError::SchemaDrift("mapped period kind conflicts with its taxonomy"));
                }
            }
            by_concept.entry(name.clone()).or_default().push(i);
        }
        cells.push(MappedCell { rule_id: rule.id().into(), status: if rule.collected() { CellStatus::Absent } else { CellStatus::NotCollected }, facts: Vec::new() });
    }
    let document = decode_xbrl_with_limits(bytes, taxonomy, limits.xbrl).map_err(ExtractionError::Decode)?;
    if document.schema_refs.is_empty() || document.schema_refs.iter().any(|s|
        s.package_id != pin.package_id || s.version != pin.version || s.entrypoint != pin.entrypoint
            || s.package_sha256 != pin.package_sha256 || s.entrypoint_sha256 != pin.entrypoint_sha256) {
        return Err(ExtractionError::SchemaDrift("instance declares a different taxonomy than its map"));
    }
    // No caller-provided CID can relabel a decoded source entity. Even an
    // unrequested source concept cannot conceal a second entity in this instance.
    if document.contexts.iter().any(|c| c.entity.scheme != request.entity_scheme || c.entity.identifier != request.entity_identifier) {
        return Err(ExtractionError::IdentityMismatch);
    }
    let mut duplicates = vec![None; document.facts.len()];
    for group in &document.duplicate_groups {
        for index in &group.fact_indices { duplicates[*index] = Some(group.status); }
    }
    let mut rows = 0usize;
    let mut comparisons = 0usize;
    let mut retained = 0usize;
    let mut unmapped = Vec::new();
    for (fact_index, fact) in document.facts.iter().enumerate() {
        let Some(context_index) = fact.context_index else {
            unmapped.push(UnmappedFact { fact_index, reason: UnmappedReason::Tuple }); continue;
        };
        let context = &document.contexts[context_index];
        let Some(candidates) = by_concept.get(&fact.concept) else {
            unmapped.push(UnmappedFact { fact_index, reason: UnmappedReason::UnmappedConcept }); continue;
        };
        let mut matches = Vec::new();
        let mut reason = UnmappedReason::OutsideRequestedPeriod;
        for candidate in candidates {
            let rule = selected[*candidate];
            let cost = 1 + rule.dimensions().len()
                + context.segment.as_ref().map_or(0, |v| v.members.len())
                + context.scenario.as_ref().map_or(0, |v| v.members.len());
            comparisons = comparisons.checked_add(cost).ok_or(ExtractionError::ResourceLimit("mapping comparisons"))?;
            if comparisons > limits.max_comparisons { return Err(ExtractionError::ResourceLimit("mapping comparisons")); }
            if context.period != request.periods[rule.period()] { continue; }
            reason = UnmappedReason::OutsideRequestedDimensions;
            match dimensions_match(rule, context) {
                DimensionResult::Matches => matches.push(*candidate),
                DimensionResult::Unsupported => reason = UnmappedReason::UnsupportedContext,
                DimensionResult::Mismatch => {},
            }
        }
        if matches.is_empty() { unmapped.push(UnmappedFact { fact_index, reason }); continue; }
        let ambiguous = matches.len() > 1;
        for candidate in matches {
            rows = rows.checked_add(1).ok_or(ExtractionError::ResourceLimit("mapped rows"))?;
            if rows > limits.max_rows { return Err(ExtractionError::ResourceLimit("mapped rows")); }
            let rule = selected[candidate];
            let mut issues = Vec::new();
            if let Some(status) = duplicates[fact_index] {
                issues.push(ExtractionIssue { kind: ExtractionIssueKind::Duplicate(status), detail: "Conflicted: duplicate observations retain every locator and have no implicit winner" });
            }
            if ambiguous {
                issues.push(ExtractionIssue { kind: ExtractionIssueKind::AmbiguousMapping, detail: "SchemaDrift: exact source context matches multiple mapped cells" });
            }
            if fact.declared_type.as_ref() != rule.declared_type() {
                issues.push(ExtractionIssue { kind: ExtractionIssueKind::DatatypeMismatch, detail: "SchemaDrift: source datatype differs from mapped declaration" });
            }
            if fact.parent_tuple.is_some() || matches!(fact.value, XbrlValue::Tuple { .. } | XbrlValue::Fraction { .. }) {
                issues.push(ExtractionIssue { kind: ExtractionIssueKind::UnsupportedFact, detail: "tuple/fraction schedule facts need an explicit supported transformation" });
            }
            if !unit_matches(rule, fact, &document) {
                issues.push(ExtractionIssue { kind: ExtractionIssueKind::UndeclaredUnit, detail: "UndeclaredUnit: source unit measures differ from the exact map binding" });
            }
            if fact.text.len() > limits.max_value_bytes { return Err(ExtractionError::ResourceLimit("one mapped value")); }
            retained = retained.checked_add(fact.text.len()).ok_or(ExtractionError::ResourceLimit("mapped value bytes"))?;
            if retained > limits.max_retained_value_bytes { return Err(ExtractionError::ResourceLimit("mapped value bytes")); }
            let value = match convert_value(fact, rule) {
                Ok(value) => Some(value),
                Err(()) => {
                    issues.push(ExtractionIssue { kind: ExtractionIssueKind::InvalidValue, detail: "source value cannot be represented by the pinned exact transformation" });
                    None
                }
            };
            cells[candidate].status = CellStatus::Present;
            cells[candidate].facts.push(ExtractedFact { fact_index, context_index, value, issues });
        }
    }
    // Selected rules inherit the map's stable id order; no value sorting erases
    // a duplicate or changes its original source location.
    Ok(ExtractionBatch { document, mapping: mapping.clone(), request: request.clone(), cells, unmapped })
}
fn validate_request(request: &ExtractionRequest, mapping: &ConceptMap) -> Result<(), ExtractionError> {
    if !mapping.applies_on(request.effective_on) { return Err(ExtractionError::SchemaDrift("mapping is not effective at the requested source coordinate")); }
    if request.entity_scheme.is_empty() || request.entity_identifier.is_empty()
        || request.entity_scheme.len() > 4096 || request.entity_identifier.len() > 4096
        || request.periods.len() > 4096 {
        return Err(ExtractionError::InvalidRequest("bounded exact entity and period selectors required"));
    }
    for rule in mapping.rules().iter().filter(|r| r.address().form == request.form) {
        if !request.periods.contains_key(rule.period()) {
            return Err(ExtractionError::InvalidRequest("every current/prior column needs its named exact period"));
        }
    }
    for (key, period) in &request.periods {
        if key.is_empty() || key.len() > 4096 {
            return Err(ExtractionError::InvalidRequest("period selector key bound"));
        }
        let length = match period {
            XbrlPeriod::Instant(date) => date.lexical.len(),
            XbrlPeriod::Duration { start, end } => start.lexical.len().checked_add(end.lexical.len()).ok_or(ExtractionError::InvalidRequest("period bytes"))?,
            XbrlPeriod::Forever => return Err(ExtractionError::InvalidRequest("schedule periods must be finite")),
        };
        if length > 256 { return Err(ExtractionError::InvalidRequest("period byte bound")); }
    }
    Ok(())
}

enum DimensionResult { Matches, Mismatch, Unsupported }
fn dimensions_match(rule: &MappingRule, context: &XbrlContext<'_>) -> DimensionResult {
    let mut seen = BTreeSet::new();
    let mut count = 0usize;
    for (container, value) in [(DimensionContainer::Segment, &context.segment), (DimensionContainer::Scenario, &context.scenario)] {
        if let Some(value) = value {
            for member in &value.members {
                count += 1;
                let axis = match member {
                    ContextMember::Explicit { dimension, .. } | ContextMember::Typed { dimension, .. } => dimension,
                    ContextMember::Other(_) => return DimensionResult::Unsupported,
                };
                if !seen.insert(axis) { return DimensionResult::Unsupported; }
                let Ok(index) = rule.dimensions().binary_search_by(|d| d.axis.cmp(axis)) else { return DimensionResult::Mismatch; };
                let expected = &rule.dimensions()[index];
                if expected.container != container { return DimensionResult::Mismatch; }
                let matches = match (&expected.value, member) {
                    (DimensionMatch::Explicit(expected), ContextMember::Explicit { member, .. }) => expected == member,
                    (DimensionMatch::Typed { domain: expected, text, excluded_texts }, ContextMember::Typed { domain, fragment, .. }) =>
                        expected == domain && text.as_ref().is_none_or(|t| t == &fragment.text) && !excluded_texts.contains(&fragment.text),
                    _ => false,
                };
                if !matches { return DimensionResult::Mismatch; }
            }
        }
    }
    if count == rule.dimensions().len() { DimensionResult::Matches } else { DimensionResult::Mismatch }
}
fn unit_matches(rule: &MappingRule, fact: &XbrlFact<'_>, document: &XbrlDocument<'_>) -> bool {
    match (rule.unit(), fact.unit_index) {
        (None, None) => true,
        (Some(binding), None) => matches!(&binding.measures, UnitMeasures::Product(v) if v.is_empty()),
        (Some(binding), Some(index)) => same_measures(&binding.measures, &document.units[index].measures),
        _ => false,
    }
}
fn same_measures(a: &UnitMeasures, b: &UnitMeasures) -> bool {
    fn parts(unit: &UnitMeasures) -> (&[ExpandedName], &[ExpandedName]) {
        match unit {
            UnitMeasures::Product(v) => (v.as_slice(), &[]),
            UnitMeasures::Divide { numerator, denominator } => (numerator.as_slice(), denominator.as_slice()),
        }
    }
    fn same(a: &[ExpandedName], b: &[ExpandedName]) -> bool {
        if a.len() != b.len() { return false; }
        // Map lists are bounded to sixteen entries and already sorted. A source
        // list of a different length fails before allocation or sorting.
        let mut right: Vec<_> = b.iter().collect();
        right.sort();
        a.iter().eq(right)
    }
    let (an, ad) = parts(a); let (bn, bd) = parts(b);
    same(an, bn) && same(ad, bd)
}
fn convert_value(fact: &XbrlFact<'_>, rule: &MappingRule) -> Result<MappedValue, ()> {
    if fact.nil { return Ok(MappedValue::Nil); }
    if fact.text.bytes().all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n')) { return Ok(MappedValue::Blank); }
    match rule.transform().ok_or(())? {
        ValueTransform::Decimal => parse_decimal(&fact.text).map(MappedValue::Decimal).map_err(|_| ()),
        ValueTransform::DurationHours => parse_duration_hours(&fact.text).map(MappedValue::DurationHours).map_err(|_| ()),
        ValueTransform::DateSupport => parse_peak_dates(&fact.text).map(|v| MappedValue::DateSupport(v.into_support())).map_err(|_| ()),
        ValueTransform::Text => Ok(MappedValue::Text(fact.text.clone())),
    }
}
