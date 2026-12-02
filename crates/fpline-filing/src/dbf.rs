//! Exact, pinned legacy schedule mapping. A physical row is never a CID lookup.
//!
//! The caller supplies the reviewed table layout and mapping pins. Respondent
//! identifiers, report years and row keys are read from the actual DBF bytes;
//! current and prior columns remain separate. No file/header date establishes
//! publication, and a deleted row is retained as evidence, not selected as data.
use crate::{lexical::Decimal, mapping::ScheduleAddress};
use fpline_xbrl::{
    DbfLimits, DbfTable, DbfValue, DecodeError, FieldType, decode_dbf_with_limits,
    sha256::sha256_bytes,
};
use std::{collections::{BTreeMap, BTreeSet}, fmt, ops::Range};

pub const DBF_SCHEDULE_PARSER_ID: &str = "fpline-filing.dbf-schedule";
pub const DBF_SCHEDULE_PARSER_VERSION: &str = "1";
const MAX_RULES: usize = 4096;
const MAX_SELECTOR_FIELDS: usize = 64;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DbfExtractionError {
    Decode(DecodeError),
    InvalidMapping(&'static str),
    InvalidRequest(&'static str),
    SourceMismatch,
    MappingMismatch,
    SchemaDrift,
    InvalidIdentity { record_index: usize, field_index: usize },
    Limit,
    Conflicted,
    Incomplete,
    UnaskedAsZero,
}
impl DbfExtractionError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::SourceMismatch => Some(247),
            Self::MappingMismatch | Self::SchemaDrift => Some(242),
            Self::Conflicted => Some(207),
            Self::Incomplete => Some(270),
            Self::UnaskedAsZero => Some(250),
            _ => None,
        }
    }
}
impl fmt::Display for DbfExtractionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{self:?}") }
}
impl std::error::Error for DbfExtractionError {}
impl From<DecodeError> for DbfExtractionError {
    fn from(value: DecodeError) -> Self { Self::Decode(value) }
}

/// No implicit code-page decoding or trimming is applied to text selectors.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DbfKeyValue { Integer(i128), ExactBytes(Vec<u8>) }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DbfColumnPeriod { CurrentYear, PriorYear }

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DbfUnitBinding {
    pub unit: String,
    pub basis: Option<String>,
    pub currency: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DbfScheduleRule {
    pub id: String,
    pub address: ScheduleAddress,
    pub row: DbfKeyValue,
    /// Additional exact record keys, e.g. a supplement or reporting-period key.
    pub selectors: BTreeMap<String, DbfKeyValue>,
    pub value_field: String,
    pub period: DbfColumnPeriod,
    pub unit: DbfUnitBinding,
    pub required: bool,
    pub collected: bool,
}

/// A source-owner specification, not an inferred description of arbitrary data.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DbfScheduleSpec {
    pub table: String,
    pub first_report_year: i32,
    pub last_report_year: i32,
    pub structure_sha256: [u8; 32],
    pub respondent_field: String,
    pub report_year_field: String,
    pub row_field: String,
    pub rules: Vec<DbfScheduleRule>,
}
impl DbfScheduleSpec {
    /// Domain-separated, length-framed mapping identity. This helper supports
    /// pin preparation; calculating a hash is not independent qualification.
    pub fn sha256(&self) -> Result<[u8; 32], DbfExtractionError> {
        validate_spec(self)?;
        let mut bytes = b"fpline-filing.dbf-mapping\0\x01".to_vec();
        text(&mut bytes, &self.table);
        bytes.extend_from_slice(&self.first_report_year.to_be_bytes());
        bytes.extend_from_slice(&self.last_report_year.to_be_bytes());
        bytes.extend_from_slice(&self.structure_sha256);
        text(&mut bytes, &self.respondent_field);
        text(&mut bytes, &self.report_year_field);
        text(&mut bytes, &self.row_field);
        count(&mut bytes, self.rules.len());
        for rule in &self.rules {
            text(&mut bytes, &rule.id);
            // The enum's Debug spelling is not a wire format.
            bytes.push(form_tag(&rule.address.form)?);
            text(&mut bytes, &rule.address.page);
            text(&mut bytes, &rule.address.line);
            text(&mut bytes, &rule.address.column);
            key(&mut bytes, &rule.row);
            count(&mut bytes, rule.selectors.len());
            for (field, value) in &rule.selectors { text(&mut bytes, field); key(&mut bytes, value); }
            text(&mut bytes, &rule.value_field);
            bytes.push(match rule.period { DbfColumnPeriod::CurrentYear => 0, DbfColumnPeriod::PriorYear => 1 });
            text(&mut bytes, &rule.unit.unit);
            optional_text(&mut bytes, rule.unit.basis.as_deref());
            optional_text(&mut bytes, rule.unit.currency.as_deref());
            bytes.extend_from_slice(&[u8::from(rule.required), u8::from(rule.collected)]);
        }
        Ok(sha256_bytes(&bytes))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DbfScheduleMap { spec: DbfScheduleSpec, sha256: [u8; 32] }
impl DbfScheduleMap {
    pub fn from_pinned(spec: DbfScheduleSpec, expected_sha256: [u8; 32]) -> Result<Self, DbfExtractionError> {
        let sha256 = spec.sha256()?;
        if sha256 != expected_sha256 { return Err(DbfExtractionError::MappingMismatch); }
        Ok(Self { spec, sha256 })
    }
    pub fn spec(&self) -> &DbfScheduleSpec { &self.spec }
    pub const fn sha256(&self) -> [u8; 32] { self.sha256 }
    pub fn rule(&self, id: &str) -> Option<&DbfScheduleRule> { self.spec.rules.iter().find(|r| r.id == id) }
}

/// Physical structure excludes record counts/update dates and includes all
/// semantic descriptors, in order. Data changes cannot silently change a schema.
pub fn structure_sha256(table: &DbfTable<'_>) -> [u8; 32] {
    let mut bytes = b"fpline-filing.dbf-structure\0\x01".to_vec();
    let h = table.header();
    bytes.extend_from_slice(&[h.version, h.code_page, h.table_flags]);
    bytes.extend_from_slice(&h.header_length.to_le_bytes());
    bytes.extend_from_slice(&h.record_length.to_le_bytes());
    count(&mut bytes, table.fields().len());
    for field in table.fields() {
        text(&mut bytes, field.name);
        bytes.push(match field.field_type {
            FieldType::Character => 0, FieldType::Numeric => 1,
            FieldType::Float => 2, FieldType::Memo => 3,
        });
        bytes.extend_from_slice(&[field.length, field.decimal_count, field.flags]);
        count(&mut bytes, field.record_offset);
    }
    sha256_bytes(&bytes)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DbfExtractionRequest {
    pub table: String,
    pub respondent: u32,
    pub report_year: i32,
    pub source_sha256: [u8; 32],
    pub memo_sha256: Option<[u8; 32]>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DbfExtractionLimits {
    pub decode: DbfLimits,
    pub max_observations: usize,
    pub max_selector_checks: usize,
}
impl Default for DbfExtractionLimits {
    fn default() -> Self {
        Self { decode: DbfLimits::default(), max_observations: 1_000_000, max_selector_checks: 8_000_000 }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DbfCellStatus { Present, Blank, Absent, NotCollected, Conflicted }

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DbfObservation<'a> {
    record_index: usize,
    record_byte_range: Range<usize>,
    field_index: usize,
    byte_range: Range<usize>,
    raw_token: &'a [u8],
    value: Option<Decimal>,
    declared_decimal_count: u8,
    deleted: bool,
}
impl<'a> DbfObservation<'a> {
    pub const fn record_index(&self) -> usize { self.record_index }
    pub fn record_byte_range(&self) -> &Range<usize> { &self.record_byte_range }
    pub const fn field_index(&self) -> usize { self.field_index }
    pub fn byte_range(&self) -> &Range<usize> { &self.byte_range }
    pub const fn raw_token(&self) -> &'a [u8] { self.raw_token }
    pub fn value(&self) -> Option<&Decimal> { self.value.as_ref() }
    pub const fn declared_decimal_count(&self) -> u8 { self.declared_decimal_count }
    pub const fn deleted(&self) -> bool { self.deleted }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DbfMappedCell<'a> {
    rule_id: String,
    reporting_year: i32,
    status: DbfCellStatus,
    observations: Vec<DbfObservation<'a>>,
}
impl<'a> DbfMappedCell<'a> {
    pub fn rule_id(&self) -> &str { &self.rule_id }
    pub const fn reporting_year(&self) -> i32 { self.reporting_year }
    pub const fn status(&self) -> DbfCellStatus { self.status }
    pub fn observations(&self) -> &[DbfObservation<'a>] { &self.observations }
    /// A retained blank still needs a unique, active source row. Deleted,
    /// absent, unasked and conflicting rows never become blank observations.
    pub(crate) fn require_observed(&self) -> Result<&DbfObservation<'a>, DbfExtractionError> {
        match self.status {
            DbfCellStatus::Conflicted => Err(DbfExtractionError::Conflicted),
            DbfCellStatus::NotCollected => Err(DbfExtractionError::UnaskedAsZero),
            DbfCellStatus::Absent => Err(DbfExtractionError::Incomplete),
            DbfCellStatus::Present | DbfCellStatus::Blank => self.observations.iter().find(|x| !x.deleted)
                .ok_or(DbfExtractionError::Incomplete),
        }
    }
    pub fn require_usable(&self) -> Result<&DbfObservation<'a>, DbfExtractionError> {
        let observed = self.require_observed()?;
        if observed.value().is_none() { return Err(DbfExtractionError::Incomplete); }
        Ok(observed)
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct DbfExtractionBatch<'a> {
    table: DbfTable<'a>,
    mapping: DbfScheduleMap,
    request: DbfExtractionRequest,
    cells: Vec<DbfMappedCell<'a>>,
    unmatched_records: Vec<usize>,
}
impl<'a> DbfExtractionBatch<'a> {
    pub fn table(&self) -> &DbfTable<'a> { &self.table }
    pub fn mapping(&self) -> &DbfScheduleMap { &self.mapping }
    pub fn request(&self) -> &DbfExtractionRequest { &self.request }
    pub fn cells(&self) -> &[DbfMappedCell<'a>] { &self.cells }
    /// Selected respondent/year records outside this mapping, including deleted
    /// rows. Their bytes remain in table(); a consumer can audit its census.
    pub fn unmatched_records(&self) -> &[usize] { &self.unmatched_records }
    pub fn cell(&self, id: &str) -> Option<&DbfMappedCell<'a>> { self.cells.iter().find(|c| c.rule_id == id) }
    pub fn require_complete(&self) -> Result<(), DbfExtractionError> {
        for (rule, cell) in self.mapping.spec.rules.iter().zip(&self.cells) {
            if rule.required && rule.collected { cell.require_usable()?; }
        }
        Ok(())
    }
}

pub fn extract_dbf<'a>(
    bytes: &'a [u8], memo: Option<&'a [u8]>, map: &DbfScheduleMap,
    request: &DbfExtractionRequest, limits: DbfExtractionLimits,
) -> Result<DbfExtractionBatch<'a>, DbfExtractionError> {
    if request.table != map.spec.table || request.respondent == 0 || !(2..=9999).contains(&request.report_year) {
        return Err(DbfExtractionError::InvalidRequest("table, respondent or report year"));
    }
    if request.report_year < map.spec.first_report_year || request.report_year > map.spec.last_report_year {
        return Err(DbfExtractionError::SchemaDrift);
    }
    if bytes.len() > limits.decode.max_dbf_bytes || memo.is_some_and(|b| b.len() > limits.decode.max_fpt_bytes) {
        return Err(DbfExtractionError::Limit);
    }
    if sha256_bytes(bytes) != request.source_sha256 || memo.map(sha256_bytes) != request.memo_sha256 {
        return Err(DbfExtractionError::SourceMismatch);
    }
    let table = decode_dbf_with_limits(bytes, memo, limits.decode)?;
    if structure_sha256(&table) != map.spec.structure_sha256 { return Err(DbfExtractionError::SchemaDrift); }
    let fields: BTreeMap<&str, usize> = table.fields().iter().enumerate().map(|(i, f)| (f.name, i)).collect();
    let index = |field: &str| fields.get(field).copied().ok_or(DbfExtractionError::SchemaDrift);
    let respondent = index(&map.spec.respondent_field)?;
    let year = index(&map.spec.report_year_field)?;
    let row = index(&map.spec.row_field)?;
    for i in [respondent, year] {
        if !matches!(table.fields()[i].field_type, FieldType::Numeric | FieldType::Float) {
            return Err(DbfExtractionError::SchemaDrift);
        }
    }
    let mut cells = Vec::with_capacity(map.spec.rules.len());
    let mut selectors = Vec::with_capacity(map.spec.rules.len());
    for rule in &map.spec.rules {
        if !key_field_compatible(&table.fields()[row], &rule.row) { return Err(DbfExtractionError::SchemaDrift); }
        let value_index = if rule.collected { Some(index(&rule.value_field)?) } else { None };
        if let Some(i) = value_index {
            if !matches!(table.fields()[i].field_type, FieldType::Numeric | FieldType::Float) {
                return Err(DbfExtractionError::SchemaDrift);
            }
        }
        let additional = rule.selectors.iter().map(|(f, v)| index(f).map(|i| (i, v))).collect::<Result<Vec<_>, _>>()?;
        if additional.iter().any(|(i, value)| !key_field_compatible(&table.fields()[*i], value)) {
            return Err(DbfExtractionError::SchemaDrift);
        }
        selectors.push((value_index, additional));
        cells.push(DbfMappedCell {
            rule_id: rule.id.clone(),
            reporting_year: request.report_year - i32::from(rule.period == DbfColumnPeriod::PriorYear),
            status: if rule.collected { DbfCellStatus::Absent } else { DbfCellStatus::NotCollected },
            observations: Vec::new(),
        });
    }
    let mut checks = 0usize;
    let mut observations = 0usize;
    let mut unmatched_records = Vec::new();
    for record in table.records() {
        // Physical parsing already validates each record. Identity fields must
        // be integer values; an unsupported identity cannot become an empty row.
        let respondent_cell = record.cell(respondent)?.ok_or(DbfExtractionError::SchemaDrift)?;
        let year_cell = record.cell(year)?.ok_or(DbfExtractionError::SchemaDrift)?;
        let actual_respondent = integer_key(&respondent_cell.value)
            .ok_or(DbfExtractionError::InvalidIdentity { record_index: record.index(), field_index: respondent })?;
        let actual_year = integer_key(&year_cell.value)
            .ok_or(DbfExtractionError::InvalidIdentity { record_index: record.index(), field_index: year })?;
        if actual_respondent != i128::from(request.respondent) || actual_year != i128::from(request.report_year) { continue; }
        let row_cell = record.cell(row)?.ok_or(DbfExtractionError::SchemaDrift)?;
        let mut matched = false;
        for ((rule, (value_index, additional)), cell) in map.spec.rules.iter().zip(&selectors).zip(&mut cells) {
            checks = checks.checked_add(1 + additional.len()).ok_or(DbfExtractionError::Limit)?;
            if checks > limits.max_selector_checks { return Err(DbfExtractionError::Limit); }
            let Some(value_index) = *value_index else { continue; };
            if !matches_key(&row_cell.value, &rule.row) { continue; }
            let mut selected = true;
            for (i, expected) in additional {
                let candidate = record.cell(*i)?.ok_or(DbfExtractionError::SchemaDrift)?;
                if !matches_key(&candidate.value, expected) { selected = false; break; }
            }
            if !selected { continue; }
            matched = true;
            observations = observations.checked_add(1).ok_or(DbfExtractionError::Limit)?;
            if observations > limits.max_observations { return Err(DbfExtractionError::Limit); }
            let value = record.cell(value_index)?.ok_or(DbfExtractionError::SchemaDrift)?;
            let decimal = match value.value {
                DbfValue::BlankNumeric => None,
                DbfValue::Decimal(d) => Some(Decimal { mantissa: d.coefficient, scale: d.scale, source_scale: d.scale }),
                _ => return Err(DbfExtractionError::SchemaDrift),
            };
            cell.observations.push(DbfObservation {
                record_index: record.index(),
                record_byte_range: record.byte_offset()..record.byte_offset() + record.raw_bytes().len(),
                field_index: value_index,
                byte_range: value.byte_offset..value.byte_offset + value.raw.len(),
                raw_token: value.raw, value: decimal,
                declared_decimal_count: table.fields()[value_index].decimal_count,
                deleted: record.deleted(),
            });
        }
        if !matched { unmatched_records.push(record.index()); }
    }
    for cell in &mut cells {
        if cell.status == DbfCellStatus::NotCollected { continue; }
        let mut active = cell.observations.iter().filter(|x| !x.deleted);
        cell.status = match (active.next(), active.next()) {
            (None, _) => DbfCellStatus::Absent,
            (Some(_), Some(_)) => DbfCellStatus::Conflicted,
            (Some(value), None) if value.value.is_none() => DbfCellStatus::Blank,
            (Some(_), None) => DbfCellStatus::Present,
        };
    }
    Ok(DbfExtractionBatch { table, mapping: map.clone(), request: request.clone(), cells, unmatched_records })
}

fn integer_key(actual: &DbfValue<'_>) -> Option<i128> {
    let DbfValue::Decimal(d) = actual else { return None; };
    let divisor = 10i128.checked_pow(u32::from(d.scale))?;
    (d.coefficient % divisor == 0).then_some(d.coefficient / divisor)
}
fn key_field_compatible(field: &fpline_xbrl::DbfField<'_>, expected: &DbfKeyValue) -> bool {
    match expected {
        DbfKeyValue::Integer(_) => matches!(field.field_type, FieldType::Numeric | FieldType::Float),
        DbfKeyValue::ExactBytes(bytes) => field.field_type == FieldType::Character
            && field.flags & 0x04 == 0 && bytes.len() == usize::from(field.length),
    }
}
fn matches_key(actual: &DbfValue<'_>, expected: &DbfKeyValue) -> bool {
    match (actual, expected) {
        (_, DbfKeyValue::Integer(wanted)) => integer_key(actual) == Some(*wanted),
        (DbfValue::Character { bytes, binary: false }, DbfKeyValue::ExactBytes(wanted)) => *bytes == wanted.as_slice(),
        _ => false,
    }
}

fn validate_spec(spec: &DbfScheduleSpec) -> Result<(), DbfExtractionError> {
    use DbfExtractionError::InvalidMapping as Bad;
    for value in [&spec.table, &spec.respondent_field, &spec.report_year_field, &spec.row_field] {
        if value.is_empty() || value.len() > 256 || value.chars().any(char::is_control) { return Err(Bad("table/key name")); }
    }
    if spec.rules.is_empty() || spec.rules.len() > MAX_RULES { return Err(Bad("rule count")); }
    if !(2..=9999).contains(&spec.first_report_year) || !(spec.first_report_year..=9999).contains(&spec.last_report_year) {
        return Err(Bad("mapping reporting-year validity"));
    }
    if BTreeSet::from([&spec.respondent_field, &spec.report_year_field, &spec.row_field]).len() != 3 {
        return Err(Bad("identity fields must be distinct"));
    }
    let mut ids = BTreeSet::new();
    let mut addresses = BTreeSet::new();
    let form = &spec.rules[0].address.form;
    for rule in &spec.rules {
        if rule.required && !rule.collected { return Err(Bad("a required cell cannot be uncollected")); }
        form_tag(&rule.address.form)?;
        if &rule.address.form != form { return Err(Bad("mixed forms")); }
        for value in [&rule.id, &rule.address.page, &rule.address.line, &rule.address.column, &rule.value_field, &rule.unit.unit] {
            if value.is_empty() || value.len() > 256 || value.chars().any(char::is_control) { return Err(Bad("rule text")); }
        }
        if !ids.insert(&rule.id) || !addresses.insert((&rule.address.page, &rule.address.line, &rule.address.column)) {
            return Err(Bad("duplicate rule/address"));
        }
        if rule.selectors.len() > MAX_SELECTOR_FIELDS { return Err(Bad("selector count")); }
        validate_key(&rule.row)?;
        for (field, value) in &rule.selectors {
            if field.is_empty() || field.len() > 10 || [
                &spec.respondent_field, &spec.report_year_field, &spec.row_field,
            ].contains(&field) { return Err(Bad("duplicate/invalid selector field")); }
            validate_key(value)?;
        }
        if rule.unit.basis.is_some() == rule.unit.currency.is_some() { return Err(Bad("exactly one basis or currency required")); }
        for value in [&rule.unit.basis, &rule.unit.currency].into_iter().flatten() {
            if value.is_empty() || value.len() > 256 || value.chars().any(char::is_control) { return Err(Bad("unit binding")); }
        }
    }
    for (index, rule) in spec.rules.iter().enumerate().filter(|(_, r)| r.collected) {
        for other in spec.rules[..index].iter().filter(|r| r.collected) {
            if rule.row == other.row && rule.value_field == other.value_field
                && !rule.selectors.iter().any(|(field, value)| other.selectors.get(field).is_some_and(|v| v != value)) {
                // Changing an output address or period does not create another
                // source cell. Selectors must prove these observations disjoint.
                return Err(Bad("overlapping source selectors"));
            }
        }
    }
    Ok(())
}
fn validate_key(value: &DbfKeyValue) -> Result<(), DbfExtractionError> {
    if matches!(value, DbfKeyValue::ExactBytes(bytes) if bytes.is_empty() || bytes.len() > 255) {
        Err(DbfExtractionError::InvalidMapping("selector bytes"))
    } else { Ok(()) }
}
fn form_tag(form: &fpline_claim::FilingForm) -> Result<u8, DbfExtractionError> {
    use fpline_claim::FilingForm::*;
    match form {
        Form2 => Ok(0), Form2A => Ok(1), Form6 => Ok(3),
        _ => Err(DbfExtractionError::InvalidMapping("supported annual FERC form required")),
    }
}
fn count(bytes: &mut Vec<u8>, value: usize) { bytes.extend_from_slice(&(value as u64).to_be_bytes()); }
fn text(bytes: &mut Vec<u8>, value: &str) { count(bytes, value.len()); bytes.extend_from_slice(value.as_bytes()); }
fn optional_text(bytes: &mut Vec<u8>, value: Option<&str>) {
    bytes.push(u8::from(value.is_some())); if let Some(value) = value { text(bytes, value); }
}
fn key(bytes: &mut Vec<u8>, value: &DbfKeyValue) {
    match value {
        DbfKeyValue::Integer(value) => { bytes.push(0); bytes.extend_from_slice(&value.to_be_bytes()); }
        DbfKeyValue::ExactBytes(value) => { bytes.push(1); count(bytes, value.len()); bytes.extend_from_slice(value); }
    }
}
