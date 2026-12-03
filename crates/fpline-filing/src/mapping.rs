//! One bounded concept map for ingest and rendering, pinned to exact taxonomy bytes.
//!
//! A mapping is a source-owner assertion, not an independent oracle. Its digest,
//! citations and effective interval survive extraction. No default taxonomy,
//! renamed concept, dimension, unit, currency or reporting basis is supplied.
use fpline_claim::FilingForm;
use fpline_registry::profile::{self, Table, Value};
use fpline_time::CivilDate;
use fpline_xbrl::sha256::sha256_bytes;
use fpline_xbrl::xbrl::UnitMeasures;
use fpline_xbrl::xml::{ExpandedName, is_ncname};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const MAP_SCHEMA_VERSION: i64 = 1;
const MAX_RULES: usize = 4096;
const MAX_DIMENSIONS: usize = 128;
const MAX_TEXT: usize = 4096;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MappingErrorKind { DigestMismatch, Syntax, MissingField, UnknownField, WrongType, InvalidValue, DuplicateIdentity, ResourceLimit }
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MappingError {
    pub kind: MappingErrorKind,
    pub row: String,
    pub field: String,
    pub detail: &'static str,
}
impl MappingError {
    pub const fn refusal_code(&self) -> u16 { 242 }
}
impl fmt::Display for MappingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FPLINE-REF-242 SchemaDrift: concept map {}.{}: {}", self.row, self.field, self.detail)
    }
}
impl std::error::Error for MappingError {}
fn err(row: &str, field: &str, kind: MappingErrorKind, detail: &'static str) -> MappingError {
    MappingError { kind, row: row.into(), field: field.into(), detail }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TaxonomyPin {
    pub package_id: String,
    pub version: String,
    pub entrypoint: String,
    pub package_sha256: [u8; 32],
    pub entrypoint_sha256: [u8; 32],
}
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct ScheduleAddress {
    pub form: FilingForm,
    pub page: String,
    pub line: String,
    pub column: String,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ValueTransform { Decimal, DurationHours, DateSupport, Text }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MemberRole { Reported, Member, Total }
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum DimensionContainer { Segment, Scenario }
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DimensionMatch {
    Explicit(ExpandedName),
    Typed {
        domain: ExpandedName,
        /// Exact full nested text, including whitespace; `None` captures a member.
        text: Option<String>,
        /// Explicit total labels may be excluded from a member rule.
        excluded_texts: BTreeSet<String>,
    },
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DimensionRule {
    pub container: DimensionContainer,
    pub axis: ExpandedName,
    pub value: DimensionMatch,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnitBinding {
    /// Empty Product means the mapped source datatype carries no XBRL unitRef.
    /// This is permitted only for a duration-to-hours mapping.
    pub measures: UnitMeasures,
    pub unit: String,
    pub basis: Option<String>,
    pub currency: Option<String>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MappingRule {
    id: String,
    address: ScheduleAddress,
    period: String,
    concept: Option<ExpandedName>,
    declared_type: Option<ExpandedName>,
    required: bool,
    transform: Option<ValueTransform>,
    unit: Option<UnitBinding>,
    dimensions: Vec<DimensionRule>,
    role: MemberRole,
    attributes: BTreeMap<String, String>,
    authority: String,
}
impl MappingRule {
    pub fn id(&self) -> &str { &self.id }
    pub fn address(&self) -> &ScheduleAddress { &self.address }
    pub fn period(&self) -> &str { &self.period }
    pub fn concept(&self) -> Option<&ExpandedName> { self.concept.as_ref() }
    pub fn declared_type(&self) -> Option<&ExpandedName> { self.declared_type.as_ref() }
    pub const fn required(&self) -> bool { self.required }
    pub const fn collected(&self) -> bool { self.concept.is_some() }
    pub const fn transform(&self) -> Option<ValueTransform> { self.transform }
    pub fn unit(&self) -> Option<&UnitBinding> { self.unit.as_ref() }
    pub fn dimensions(&self) -> &[DimensionRule] { &self.dimensions }
    pub const fn role(&self) -> MemberRole { self.role }
    pub fn attributes(&self) -> &BTreeMap<String, String> { &self.attributes }
    pub fn authority(&self) -> &str { &self.authority }
}

/// A validated, immutable view over the exact pinned registry bytes. Rows are
/// sorted by id for deterministic replay; the raw SHA still distinguishes edits.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConceptMap {
    id: String,
    sha256: [u8; 32],
    pin: TaxonomyPin,
    effective_from: CivilDate,
    effective_to: CivilDate,
    rules: Vec<MappingRule>,
}
impl ConceptMap {
    pub fn load(text: &str, expected_sha256: [u8; 32]) -> Result<Self, MappingError> {
        if text.len() > profile::MAX_BYTES {
            return Err(err("map", "bytes", MappingErrorKind::ResourceLimit, "map byte bound"));
        }
        let actual = sha256_bytes(text.as_bytes());
        if actual != expected_sha256 {
            return Err(err("map", "sha256", MappingErrorKind::DigestMismatch, "exact mapping bytes do not match pin"));
        }
        let table = profile::parse(text).map_err(|_| err("map", "syntax", MappingErrorKind::Syntax, "unsupported or malformed registry TOML"))?;
        let r = Reader { table: &table, row: "map" };
        r.fields(&["schema_version", "id", "package_id", "taxonomy_version", "entrypoint", "package_sha256", "entrypoint_sha256", "effective_from", "effective_to", "concepts"])?;
        if r.integer("schema_version")? != MAP_SCHEMA_VERSION {
            return Err(r.invalid("schema_version", "unsupported concept map schema"));
        }
        let id = r.string("id")?;
        let pin = TaxonomyPin {
            package_id: r.string("package_id")?, version: r.string("taxonomy_version")?,
            entrypoint: r.string("entrypoint")?,
            package_sha256: r.digest("package_sha256")?, entrypoint_sha256: r.digest("entrypoint_sha256")?,
        };
        let effective_from = r.date("effective_from")?;
        let effective_to = r.date("effective_to")?;
        if effective_from >= effective_to { return Err(r.invalid("effective_to", "effective interval is empty or reversed")); }
        let rows = r.array("concepts")?;
        if rows.is_empty() || rows.len() > MAX_RULES {
            return Err(err("map", "concepts", MappingErrorKind::ResourceLimit, "expected 1..4096 mapping rows"));
        }
        let mut rules = Vec::with_capacity(rows.len());
        let mut ids = BTreeSet::new();
        let mut addresses = BTreeSet::new();
        for value in rows {
            let Value::Table(table) = value else { return Err(r.wrong("concepts")); };
            let row_id = Reader { table, row: "concepts" }.string("id")?;
            let row = Reader { table, row: &row_id };
            let rule = parse_rule(&row)?;
            if !ids.insert(rule.id.clone()) || !addresses.insert(rule.address.clone()) {
                return Err(err(&row_id, "id/address", MappingErrorKind::DuplicateIdentity, "duplicate id or form/page/line/column coordinate"));
            }
            rules.push(rule);
        }
        rules.sort_by(|a, b| a.id.cmp(&b.id));
        // A source observation cannot silently become two different cells. Any
        // overlap needs disjoint period keys or exact dimension predicates.
        let mut overlap_checks = 0usize;
        for i in 0..rules.len() {
            for j in i + 1..rules.len() {
                if rules[i].concept.is_some() && rules[i].concept == rules[j].concept
                    && rules[i].address.form == rules[j].address.form
                    && rules[i].period == rules[j].period {
                    overlap_checks = overlap_checks.checked_add(1 + rules[i].dimensions.len()).ok_or_else(|| err("map", "concepts", MappingErrorKind::ResourceLimit, "mapping overlap comparison bound"))?;
                    if overlap_checks > 1_000_000 { return Err(err("map", "concepts", MappingErrorKind::ResourceLimit, "mapping overlap comparison bound")); }
                    if dimensions_overlap(&rules[i].dimensions, &rules[j].dimensions) {
                    return Err(err(&rules[j].id, "dimensions", MappingErrorKind::DuplicateIdentity, "mapping rules overlap on the same source cell"));
                    }
                }
            }
        }
        Ok(Self { id, sha256: actual, pin, effective_from, effective_to, rules })
    }
    pub fn id(&self) -> &str { &self.id }
    pub const fn sha256(&self) -> [u8; 32] { self.sha256 }
    pub fn pin(&self) -> &TaxonomyPin { &self.pin }
    pub const fn effective_from(&self) -> CivilDate { self.effective_from }
    pub const fn effective_to(&self) -> CivilDate { self.effective_to }
    pub fn rules(&self) -> &[MappingRule] { &self.rules }
    pub fn rule(&self, id: &str) -> Option<&MappingRule> {
        self.rules.binary_search_by(|r| r.id.as_str().cmp(id)).ok().map(|i| &self.rules[i])
    }
    pub fn applies_on(&self, date: CivilDate) -> bool { self.effective_from <= date && date < self.effective_to }
}

fn parse_rule(r: &Reader<'_>) -> Result<MappingRule, MappingError> {
    r.fields(&["id", "form", "page", "line", "column", "period", "required", "collected", "concept", "declared_type", "transform", "unit", "dimensions", "role", "attributes", "authority"])?;
    let id = r.string("id")?;
    let form = match r.string("form")?.as_str() {
        "2" => FilingForm::Form2, "2A" => FilingForm::Form2A,
        "3Q" => FilingForm::Form3Q, "6" => FilingForm::Form6, "6Q" => FilingForm::Form6Q,
        _ => return Err(r.invalid("form", "unsupported FERC form")),
    };
    let address = ScheduleAddress { form, page: r.string("page")?, line: r.string("line")?, column: r.string("column")? };
    let period = r.string("period")?;
    let required = r.boolean("required")?;
    let authority = r.string("authority")?;
    let collected = r.boolean("collected")?;
    let role = match r.optional_string("role")?.as_deref().unwrap_or("reported") {
        "reported" => MemberRole::Reported, "member" => MemberRole::Member, "total" => MemberRole::Total,
        _ => return Err(r.invalid("role", "role must be reported, member or total")),
    };
    let mut attributes = BTreeMap::new();
    if let Some(value) = r.table.get("attributes") {
        let Value::Table(table) = value else { return Err(r.wrong("attributes")); };
        if table.len() > 64 { return Err(r.invalid("attributes", "attribute count bound")); }
        for (k, v) in table {
            let Value::Str(v) = v else { return Err(r.wrong("attributes")); };
            bounded_text(r.row, "attributes", v, true)?;
            attributes.insert(k.clone(), v.clone());
        }
    }
    if !collected {
        if required || role != MemberRole::Reported || ["concept", "declared_type", "transform", "unit", "dimensions"].iter().any(|f| r.table.contains_key(*f)) {
            return Err(r.invalid("collected", "not-collected cells have no source selector, transformation or required value"));
        }
        return Ok(MappingRule { id, address, period, concept: None, declared_type: None, required, transform: None, unit: None, dimensions: Vec::new(), role, attributes, authority });
    }
    let concept = Some(r.qname("concept")?);
    let declared_type = Some(r.qname("declared_type")?);
    let transform = match r.string("transform")?.as_str() {
        "decimal" => ValueTransform::Decimal, "duration_hours" => ValueTransform::DurationHours,
        "date_support" => ValueTransform::DateSupport, "text" => ValueTransform::Text,
        _ => return Err(r.invalid("transform", "unsupported exact transformation")),
    };
    let unit = match r.table.get("unit") {
        Some(Value::Table(table)) => Some(parse_unit(&Reader { table, row: r.row }, transform)?),
        Some(_) => return Err(r.wrong("unit")), None => None,
    };
    if matches!(transform, ValueTransform::Decimal | ValueTransform::DurationHours) != unit.is_some() {
        return Err(r.invalid("unit", "decimal and duration mappings need an explicit unit; text/date mappings have none"));
    }
    let values = r.array("dimensions")?;
    if values.len() > MAX_DIMENSIONS { return Err(r.invalid("dimensions", "dimension count bound")); }
    let mut dimensions = Vec::with_capacity(values.len());
    let mut axes = BTreeSet::new();
    for value in values {
        let Value::Table(table) = value else { return Err(r.wrong("dimensions")); };
        let dim = parse_dimension(&Reader { table, row: r.row })?;
        if !axes.insert(dim.axis.clone()) { return Err(r.invalid("dimensions", "axis appears more than once, including across containers")); }
        dimensions.push(dim);
    }
    dimensions.sort_by(|a, b| a.axis.cmp(&b.axis));
    if role != MemberRole::Reported && dimensions.is_empty() {
        return Err(r.invalid("role", "member/total scope requires an explicit dimensional selector"));
    }
    Ok(MappingRule { id, address, period, concept, declared_type, required, transform: Some(transform), unit, dimensions, role, attributes, authority })
}
fn parse_unit(r: &Reader<'_>, transform: ValueTransform) -> Result<UnitBinding, MappingError> {
    r.fields(&["measures", "denominator", "output", "basis", "currency"])?;
    let numerator = r.qnames("measures")?;
    let denominator = if r.table.contains_key("denominator") { r.qnames("denominator")? } else { Vec::new() };
    let unit = r.string("output")?;
    let basis = r.optional_string("basis")?;
    let currency = r.optional_string("currency")?;
    if transform == ValueTransform::DurationHours {
        if !numerator.is_empty() || !denominator.is_empty() || unit != "h" || currency.is_some() {
            return Err(r.invalid("unit", "duration source has no unitRef and output must be hours"));
        }
    } else if numerator.is_empty() || (basis.is_some() == currency.is_some()) {
        return Err(r.invalid("unit", "numeric mapping needs measures and exactly one explicit basis or currency"));
    }
    if let Some(ccy) = &currency
        && (ccy != &unit || !matches!(ccy.as_str(), "USD" | "CAD"))
    {
        return Err(r.invalid("currency", "currency and output unit must explicitly agree"));
    }
    if numerator.iter().any(|n| denominator.contains(n)) {
        return Err(r.invalid("unit", "unsimplified unit divide"));
    }
    let measures = if denominator.is_empty() { UnitMeasures::Product(numerator) } else { UnitMeasures::Divide { numerator, denominator } };
    Ok(UnitBinding { measures, unit, basis, currency })
}
fn parse_dimension(r: &Reader<'_>) -> Result<DimensionRule, MappingError> {
    r.fields(&["axis", "container", "member", "domain", "text", "exclude_texts"])?;
    let axis = r.qname("axis")?;
    let container = match r.string("container")?.as_str() {
        "segment" => DimensionContainer::Segment, "scenario" => DimensionContainer::Scenario,
        _ => return Err(r.invalid("container", "dimension container must be segment or scenario")),
    };
    let value = if r.table.contains_key("member") {
        if ["domain", "text", "exclude_texts"].iter().any(|f| r.table.contains_key(*f)) {
            return Err(r.invalid("member", "explicit dimension cannot also be typed"));
        }
        DimensionMatch::Explicit(r.qname("member")?)
    } else {
        let domain = r.qname("domain")?;
        let text = match r.table.get("text") {
            None => None, Some(Value::Str(s)) => { bounded_text(r.row, "text", s, true)?; Some(s.clone()) },
            Some(_) => return Err(r.wrong("text")),
        };
        let mut excluded_texts = BTreeSet::new();
        if r.table.contains_key("exclude_texts") {
            for value in r.array("exclude_texts")? {
                let Value::Str(value) = value else { return Err(r.wrong("exclude_texts")); };
                bounded_text(r.row, "exclude_texts", value, true)?;
                if !excluded_texts.insert(value.clone()) { return Err(r.invalid("exclude_texts", "duplicate exclusion")); }
            }
        }
        if text.as_ref().is_some_and(|v| excluded_texts.contains(v)) {
            return Err(r.invalid("text", "typed-member selector excludes its own value"));
        }
        DimensionMatch::Typed { domain, text, excluded_texts }
    };
    Ok(DimensionRule { container, axis, value })
}
fn dimensions_overlap(a: &[DimensionRule], b: &[DimensionRule]) -> bool {
    if a.len() != b.len() { return false; }
    a.iter().zip(b).all(|(a, b)| {
        if a.axis != b.axis || a.container != b.container { return false; }
        match (&a.value, &b.value) {
            (DimensionMatch::Explicit(a), DimensionMatch::Explicit(b)) => a == b,
            (DimensionMatch::Typed { domain: ad, text: at, excluded_texts: ax }, DimensionMatch::Typed { domain: bd, text: bt, excluded_texts: bx }) => {
                ad == bd && match (at, bt) {
                    (Some(a), Some(b)) => a == b,
                    (Some(a), None) => !bx.contains(a),
                    (None, Some(b)) => !ax.contains(b),
                    (None, None) => true,
                }
            }
            _ => false,
        }
    })
}

struct Reader<'a> { table: &'a Table, row: &'a str }
impl Reader<'_> {
    fn fields(&self, allowed: &[&str]) -> Result<(), MappingError> {
        if let Some(key) = self.table.keys().find(|k| !allowed.contains(&k.as_str())) {
            return Err(err(self.row, key, MappingErrorKind::UnknownField, "unknown field"));
        }
        Ok(())
    }
    fn invalid(&self, field: &str, detail: &'static str) -> MappingError { err(self.row, field, MappingErrorKind::InvalidValue, detail) }
    fn wrong(&self, field: &str) -> MappingError { err(self.row, field, MappingErrorKind::WrongType, "wrong field type") }
    fn value(&self, field: &str) -> Result<&Value, MappingError> { self.table.get(field).ok_or_else(|| err(self.row, field, MappingErrorKind::MissingField, "required field is absent")) }
    fn string(&self, field: &str) -> Result<String, MappingError> {
        let Value::Str(value) = self.value(field)? else { return Err(self.wrong(field)); };
        bounded_text(self.row, field, value, false)?; Ok(value.clone())
    }
    fn optional_string(&self, field: &str) -> Result<Option<String>, MappingError> { if self.table.contains_key(field) { self.string(field).map(Some) } else { Ok(None) } }
    fn integer(&self, field: &str) -> Result<i64, MappingError> { match self.value(field)? { Value::Int(v) => Ok(*v), _ => Err(self.wrong(field)) } }
    fn boolean(&self, field: &str) -> Result<bool, MappingError> { match self.value(field)? { Value::Bool(v) => Ok(*v), _ => Err(self.wrong(field)) } }
    fn array(&self, field: &str) -> Result<&[Value], MappingError> { match self.value(field)? { Value::Array(v) => Ok(v), _ => Err(self.wrong(field)) } }
    fn date(&self, field: &str) -> Result<CivilDate, MappingError> { self.string(field)?.parse().map_err(|_| self.invalid(field, "expected a valid YYYY-MM-DD date")) }
    fn digest(&self, field: &str) -> Result<[u8; 32], MappingError> {
        let text = self.string(field)?;
        let Some(hex) = text.strip_prefix("sha256:") else { return Err(self.invalid(field, "expected sha256: plus 64 lowercase hexadecimal digits")); };
        if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
            return Err(self.invalid(field, "expected sha256: plus 64 lowercase hexadecimal digits"));
        }
        let mut output = [0; 32];
        for (i, pair) in hex.as_bytes().as_chunks::<2>().0.iter().enumerate() {
            let nibble = |b: u8| if b <= b'9' { b - b'0' } else { b - b'a' + 10 };
            output[i] = nibble(pair[0]) * 16 + nibble(pair[1]);
        }
        Ok(output)
    }
    fn qname(&self, field: &str) -> Result<ExpandedName, MappingError> { qname(self.row, field, &self.string(field)?) }
    fn qnames(&self, field: &str) -> Result<Vec<ExpandedName>, MappingError> {
        let values = self.array(field)?;
        if values.len() > 16 { return Err(self.invalid(field, "unit measure count bound")); }
        let mut result = Vec::with_capacity(values.len());
        for value in values {
            let Value::Str(value) = value else { return Err(self.wrong(field)); };
            result.push(qname(self.row, field, value)?);
        }
        // Multiplicity is meaningful (m*m), so do not deduplicate.
        result.sort(); Ok(result)
    }
}
fn bounded_text(row: &str, field: &str, text: &str, empty: bool) -> Result<(), MappingError> {
    if (!empty && text.is_empty()) || text.len() > MAX_TEXT || text.chars().any(|c| c.is_control() && !matches!(c, '\t' | '\r' | '\n')) {
        return Err(err(row, field, MappingErrorKind::InvalidValue, "text is empty, invalid or over its byte bound"));
    }
    Ok(())
}
fn qname(row: &str, field: &str, text: &str) -> Result<ExpandedName, MappingError> {
    bounded_text(row, field, text, false)?;
    let Some(rest) = text.strip_prefix('{') else { return Err(err(row, field, MappingErrorKind::InvalidValue, "expected expanded name {namespace}local")); };
    let Some((namespace, local)) = rest.split_once('}') else { return Err(err(row, field, MappingErrorKind::InvalidValue, "expected expanded name {namespace}local")); };
    if namespace.is_empty() || namespace.chars().any(|c| c.is_control() || c.is_whitespace() || matches!(c, '{' | '}')) || !is_ncname(local) {
        return Err(err(row, field, MappingErrorKind::InvalidValue, "invalid expanded name"));
    }
    Ok(ExpandedName { namespace: namespace.into(), local: local.into() })
}
