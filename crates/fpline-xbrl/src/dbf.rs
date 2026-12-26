//! Fixed-width FoxPro physical records, decoded without I/O or text transcoding.
//!
//! Header/field integers are little endian; FPT integers are big endian. See
//! CONTRACT.md for primary format references and the deliberately explicit subset.

use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Dialect {
    /// 0x03: the common legacy no-memo layout, including FoxPro 2.x.
    LegacyWithoutMemo,
    /// 0xF5: FoxPro 2.x with ten-byte ASCII memo references.
    FoxPro2Memo,
    /// 0x30: fixed-width Visual FoxPro with four-byte little-endian references.
    VisualFoxPro,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputFile { Dbf, Fpt }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Resource { DbfBytes, FptBytes, Fields, Records, Cells, MemoBytes, AddressSpace, Allocation }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DecodeErrorKind {
    Truncated,
    UnsupportedVersion(u8),
    UnknownFieldType(u8),
    UnsupportedFieldType(u8),
    UnsupportedFieldFlags(u8),
    UnsupportedTableFlags(u8),
    BadHeader(&'static str),
    InvalidDeletionFlag(u8),
    InvalidValue(&'static str),
    MissingMemoFile,
    UnexpectedMemoFile,
    InvalidMemoReference,
    UnsupportedMemoType(u32),
    TrailingBytes,
    ResourceLimit(Resource),
}

/// Bounded diagnostics contain an input coordinate, never an untrusted token.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DecodeError {
    pub file: InputFile,
    pub offset: usize,
    pub kind: DecodeErrorKind,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} at byte {}: {:?}", self.file, self.offset, self.kind)
    }
}
impl std::error::Error for DecodeError {}

/// Limits are checked before field allocation or record/memo traversal.
/// Raising them is an explicit caller policy; no source length allocates payloads.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DbfLimits {
    pub max_dbf_bytes: usize,
    pub max_fpt_bytes: usize,
    pub max_fields: usize,
    pub max_records: usize,
    pub max_cells: usize,
    pub max_memo_bytes: usize,
}

impl Default for DbfLimits {
    fn default() -> Self {
        Self {
            max_dbf_bytes: 64 * 1024 * 1024,
            max_fpt_bytes: 128 * 1024 * 1024,
            max_fields: 255,
            max_records: 1_000_000,
            max_cells: 4_000_000,
            max_memo_bytes: 16 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DbfHeader<'a> {
    pub version: u8,
    pub dialect: Dialect,
    /// The three stored YY/MM/DD bytes; not a publication or collection time.
    pub last_update: [u8; 3],
    pub record_count: u32,
    pub header_length: u16,
    pub record_length: u16,
    pub table_flags: u8,
    /// Preserved verbatim; text is not assumed to be UTF-8 or transcoded.
    pub code_page: u8,
    pub raw: &'a [u8],
    /// All 263 bytes for Visual FoxPro, including padding; empty for legacy files.
    pub database_backlink: &'a [u8],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FieldType { Character, Numeric, Float, Memo }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DbfField<'a> {
    pub name: &'a str,
    pub field_type: FieldType,
    pub length: u8,
    pub decimal_count: u8,
    pub flags: u8,
    /// Actual position after the deletion byte, derived from all preceding widths.
    pub record_offset: usize,
    /// VFP displacement; legacy files retain their uninterpreted address bytes.
    pub stored_displacement: u32,
    pub byte_offset: usize,
    pub raw: &'a [u8],
}

/// Exact lexical value = coefficient * 10^-scale, without rounding or floats.
/// Declared field precision remains separately available on DbfField.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExactDecimal { pub coefficient: i128, pub scale: u8 }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FptHeader<'a> {
    pub next_free_block: u32,
    pub block_size: u16,
    pub raw: &'a [u8],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MemoBlock<'a> {
    pub block_number: u32,
    pub byte_offset: usize,
    /// M fields require signature 1, including binary M fields.
    pub signature: u32,
    pub length: u32,
    pub raw_header: &'a [u8],
    /// Borrowed exact payload; embedded zero bytes and trailing spaces survive.
    pub bytes: &'a [u8],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DbfValue<'a> {
    /// Includes all fixed-width padding; interpretation requires the code page.
    Character { bytes: &'a [u8], binary: bool },
    /// An all-space numeric token is Blank, never zero or a nullable-field NULL.
    BlankNumeric,
    Decimal(ExactDecimal),
    /// Zero references and empty allocated blocks remain different states.
    Memo { block_number: u32, block: Option<MemoBlock<'a>>, binary: bool },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DbfCell<'a> {
    pub byte_offset: usize,
    pub raw: &'a [u8],
    pub value: DbfValue<'a>,
}

/// A validated, borrowed physical table. Only the bounded field vector allocates.
/// Every declared record and referenced memo is checked before this is returned.
#[derive(Debug, Eq, PartialEq)]
pub struct DbfTable<'a> {
    header: DbfHeader<'a>,
    fields: Vec<DbfField<'a>>,
    raw: &'a [u8],
    record_bytes: &'a [u8],
    memo_bytes: Option<&'a [u8]>,
    memo_header: Option<FptHeader<'a>>,
    limits: DbfLimits,
    has_eof_marker: bool,
}

impl<'a> DbfTable<'a> {
    pub fn header(&self) -> &DbfHeader<'a> { &self.header }
    pub fn fields(&self) -> &[DbfField<'a>] { &self.fields }
    pub fn raw_bytes(&self) -> &'a [u8] { self.raw }
    pub fn fpt_bytes(&self) -> Option<&'a [u8]> { self.memo_bytes }
    pub fn fpt_header(&self) -> Option<&FptHeader<'a>> { self.memo_header.as_ref() }
    pub fn has_eof_marker(&self) -> bool { self.has_eof_marker }

    pub fn records(&self) -> impl ExactSizeIterator<Item = DbfRecord<'_, 'a>> {
        self.record_bytes.chunks_exact(usize::from(self.header.record_length))
            .enumerate().map(move |(index, raw)| DbfRecord {
                table: self,
                index,
                byte_offset: usize::from(self.header.header_length)
                    + index * usize::from(self.header.record_length),
                raw,
            })
    }

    pub fn record(&self, index: usize) -> Option<DbfRecord<'_, 'a>> {
        let width = usize::from(self.header.record_length);
        let start = index.checked_mul(width)?;
        let end = start.checked_add(width)?;
        let raw = self.record_bytes.get(start..end)?;
        Some(DbfRecord {
            table: self, index,
            byte_offset: usize::from(self.header.header_length) + start,
            raw,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DbfRecord<'table, 'bytes> {
    table: &'table DbfTable<'bytes>,
    /// Zero-based physical record ordinal, including deleted records.
    index: usize,
    byte_offset: usize,
    raw: &'bytes [u8],
}

impl<'bytes> DbfRecord<'_, 'bytes> {
    pub const fn index(&self) -> usize { self.index }
    pub const fn byte_offset(&self) -> usize { self.byte_offset }
    pub fn raw_bytes(&self) -> &'bytes [u8] { self.raw }
    pub fn deleted(&self) -> bool { self.raw[0] == b'*' }
    pub fn cells(&self) -> impl ExactSizeIterator<Item = Result<DbfCell<'bytes>, DecodeError>> + '_ {
        self.table.fields.iter().map(move |field| decode_cell(
            self.raw, self.byte_offset, field, self.table.header.dialect,
            self.table.memo_bytes, self.table.memo_header, self.table.limits,
        ))
    }
    /// Out-of-range indices return None; no absent field becomes an empty value.
    pub fn cell(&self, index: usize) -> Result<Option<DbfCell<'bytes>>, DecodeError> {
        self.table.fields.get(index).map(|field| decode_cell(
            self.raw, self.byte_offset, field, self.table.header.dialect,
            self.table.memo_bytes, self.table.memo_header, self.table.limits,
        )).transpose()
    }
}

#[doc = "fpline-fuzz-entry: vfp_dbf"]
pub fn decode_dbf<'a>(dbf_bytes: &'a [u8], fpt_bytes: Option<&'a [u8]>) -> Result<DbfTable<'a>, DecodeError> {
    decode_dbf_with_limits(dbf_bytes, fpt_bytes, DbfLimits::default())
}

pub fn decode_dbf_with_limits<'a>(
    bytes: &'a [u8], fpt_bytes: Option<&'a [u8]>, limits: DbfLimits,
) -> Result<DbfTable<'a>, DecodeError> {
    use DecodeErrorKind as E;
    limit(bytes.len(), limits.max_dbf_bytes, InputFile::Dbf, 0, Resource::DbfBytes)?;
    let base = slice(bytes, 0, 32, InputFile::Dbf)?;
    let dialect = match base[0] {
        0x03 => Dialect::LegacyWithoutMemo,
        0xf5 => Dialect::FoxPro2Memo,
        0x30 => Dialect::VisualFoxPro,
        other => return Err(dbf(0, E::UnsupportedVersion(other))),
    };
    if base[28] & !0x03 != 0 { return Err(dbf(28, E::UnsupportedTableFlags(base[28]))); }
    if base[12..28].iter().chain(base[30..32].iter()).any(|b| *b != 0) {
        return Err(dbf(12, E::BadHeader("unsupported reserved/transaction/encryption bytes")));
    }
    let header_length = u16::from_le_bytes([base[8], base[9]]);
    let record_length = u16::from_le_bytes([base[10], base[11]]);
    let header_size = usize::from(header_length);
    let fixed = if dialect == Dialect::VisualFoxPro { 296 } else { 33 };
    if header_size < fixed || !(header_size - fixed).is_multiple_of(32) {
        return Err(dbf(8, E::BadHeader("header length does not fit its dialect")));
    }
    let field_count = (header_size - fixed) / 32;
    if field_count == 0 { return Err(dbf(8, E::BadHeader("table has no fields"))); }
    limit(field_count, limits.max_fields, InputFile::Dbf, 8, Resource::Fields)?;
    let header_bytes = slice(bytes, 0, header_size, InputFile::Dbf)?;
    let terminator = 32 + field_count * 32;
    if header_bytes[terminator] != 0x0d {
        return Err(dbf(terminator, E::BadHeader("missing field-descriptor terminator")));
    }
    let record_count = u32::from_le_bytes([base[4], base[5], base[6], base[7]]);
    let count = usize::try_from(record_count)
        .map_err(|_| dbf(4, E::ResourceLimit(Resource::AddressSpace)))?;
    limit(count, limits.max_records, InputFile::Dbf, 4, Resource::Records)?;
    let cells = count.checked_mul(field_count)
        .ok_or_else(|| dbf(4, E::ResourceLimit(Resource::Cells)))?;
    limit(cells, limits.max_cells, InputFile::Dbf, 4, Resource::Cells)?;

    let mut fields = Vec::new();
    fields.try_reserve_exact(field_count)
        .map_err(|_| dbf(8, E::ResourceLimit(Resource::Allocation)))?;
    let mut record_offset = 1usize;
    for index in 0..field_count {
        let byte_offset = 32 + index * 32;
        let raw = &header_bytes[byte_offset..byte_offset + 32];
        let field = decode_field(raw, byte_offset, record_offset, dialect)?;
        if fields.iter().any(|prior: &DbfField<'_>| prior.name.eq_ignore_ascii_case(field.name)) {
            return Err(dbf(byte_offset, E::BadHeader("duplicate field name")));
        }
        record_offset += usize::from(field.length);
        fields.push(field);
    }
    if record_offset != usize::from(record_length) {
        return Err(dbf(10, E::BadHeader("record length differs from field widths plus deletion byte")));
    }
    let has_memo = fields.iter().any(|f| f.field_type == FieldType::Memo);
    if (dialect == Dialect::LegacyWithoutMemo && (has_memo || base[28] & 0x02 != 0))
        || (dialect == Dialect::FoxPro2Memo && !has_memo)
        || (dialect == Dialect::VisualFoxPro && (base[28] & 0x02 != 0) != has_memo)
    {
        return Err(dbf(28, E::BadHeader("memo declaration disagrees with field descriptors")));
    }
    let memo_header = match (has_memo, fpt_bytes) {
        (true, Some(fpt)) => Some(decode_fpt_header(fpt, limits)?),
        (true, None) => return Err(dbf(28, E::MissingMemoFile)),
        (false, Some(_)) => return Err(dbf(28, E::UnexpectedMemoFile)),
        (false, None) => None,
    };
    let data_size = count.checked_mul(usize::from(record_length))
        .ok_or_else(|| dbf(4, E::ResourceLimit(Resource::AddressSpace)))?;
    let record_bytes = slice(bytes, header_size, data_size, InputFile::Dbf)?;
    let data_end = header_size.checked_add(data_size)
        .ok_or_else(|| dbf(4, E::ResourceLimit(Resource::AddressSpace)))?;
    let has_eof_marker = match &bytes[data_end..] {
        [] => false,
        [0x1a] => true,
        _ => return Err(dbf(data_end, E::TrailingBytes)),
    };
    let table = DbfTable {
        header: DbfHeader {
            version: base[0], dialect, last_update: [base[1], base[2], base[3]],
            record_count, header_length, record_length, table_flags: base[28], code_page: base[29],
            raw: header_bytes,
            database_backlink: &header_bytes[terminator + 1..],
        },
        fields, raw: bytes, record_bytes, memo_bytes: fpt_bytes, memo_header, limits, has_eof_marker,
    };
    // Validate the entire physical file, including deleted rows, before returning
    // it. Iteration re-decodes cheaply without allocating a vector per record.
    for record in table.records() {
        if !matches!(record.raw[0], b' ' | b'*') {
            return Err(dbf(record.byte_offset, E::InvalidDeletionFlag(record.raw[0])));
        }
        for cell in record.cells() { cell?; }
    }
    Ok(table)
}

fn decode_field<'a>(
    raw: &'a [u8], offset: usize, record_offset: usize, dialect: Dialect,
) -> Result<DbfField<'a>, DecodeError> {
    use DecodeErrorKind as E;
    let name_end = raw[..11].iter().position(|b| *b == 0)
        .ok_or_else(|| dbf(offset, E::BadHeader("unterminated field name")))?;
    if name_end == 0 || name_end > 10 || raw[name_end..11].iter().any(|b| *b != 0)
        || !raw[..name_end].iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_')
        || raw[0].is_ascii_digit()
    {
        return Err(dbf(offset, E::BadHeader("unsupported field name encoding")));
    }
    let name = std::str::from_utf8(&raw[..name_end])
        .map_err(|_| dbf(offset, E::BadHeader("non-ASCII field name")))?;
    let field_type = match raw[11] {
        b'C' => FieldType::Character,
        b'N' => FieldType::Numeric,
        b'F' => FieldType::Float,
        b'M' => FieldType::Memo,
        b'W' | b'Y' | b'B' | b'D' | b'T' | b'G' | b'I' | b'L' | b'P' | b'Q' | b'V' | b'0' =>
            return Err(dbf(offset + 11, E::UnsupportedFieldType(raw[11]))),
        other => return Err(dbf(offset + 11, E::UnknownFieldType(other))),
    };
    let flags = raw[18];
    let binary_allowed = dialect == Dialect::VisualFoxPro
        && matches!(field_type, FieldType::Character | FieldType::Memo);
    if flags != 0 && !(binary_allowed && flags == 0x04) {
        return Err(dbf(offset + 18, E::UnsupportedFieldFlags(flags)));
    }
    if raw[19..32].iter().any(|b| *b != 0) {
        return Err(dbf(offset + 19, E::BadHeader("unsupported field extension metadata")));
    }
    let length = raw[16];
    let decimal_count = raw[17];
    let valid_shape = match field_type {
        FieldType::Character => (1..=254).contains(&length) && decimal_count == 0,
        FieldType::Numeric | FieldType::Float => (1..=20).contains(&length)
            && decimal_count <= 18 && decimal_count < length,
        FieldType::Memo => decimal_count == 0
            && length == if dialect == Dialect::VisualFoxPro { 4 } else { 10 },
    };
    if !valid_shape { return Err(dbf(offset + 16, E::BadHeader("invalid field width or decimal count"))); }
    let stored_displacement = u32::from_le_bytes([raw[12], raw[13], raw[14], raw[15]]);
    if dialect == Dialect::VisualFoxPro && u64::from(stored_displacement) != record_offset as u64 {
        return Err(dbf(offset + 12, E::BadHeader("field displacement does not match its physical position")));
    }
    Ok(DbfField {
        name, field_type, length, decimal_count, flags, record_offset, stored_displacement,
        byte_offset: offset, raw,
    })
}

fn decode_cell<'a>(
    record: &'a [u8], record_offset: usize, field: &DbfField<'_>, dialect: Dialect,
    memo_bytes: Option<&'a [u8]>, memo_header: Option<FptHeader<'a>>, limits: DbfLimits,
) -> Result<DbfCell<'a>, DecodeError> {
    let offset = record_offset + field.record_offset;
    let raw = slice(record, field.record_offset, usize::from(field.length), InputFile::Dbf)
        .map_err(|mut e| { e.offset = offset; e })?;
    let value = match field.field_type {
        FieldType::Character => DbfValue::Character { bytes: raw, binary: field.flags & 4 != 0 },
        FieldType::Numeric | FieldType::Float => match decimal(raw, field.decimal_count, offset)? {
            Some(value) => DbfValue::Decimal(value),
            None => DbfValue::BlankNumeric,
        },
        FieldType::Memo => {
            let block_number = if dialect == Dialect::VisualFoxPro {
                u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]])
            } else {
                let mut value = 0u32;
                for byte in trim_spaces(raw) {
                    if !byte.is_ascii_digit() {
                        return Err(dbf(offset, DecodeErrorKind::InvalidValue("invalid ASCII memo reference")));
                    }
                    value = value.checked_mul(10).and_then(|v| v.checked_add(u32::from(byte - b'0')))
                        .ok_or_else(|| dbf(offset, DecodeErrorKind::InvalidMemoReference))?;
                }
                value
            };
            let block = if block_number == 0 { None } else {
                let bytes = memo_bytes.ok_or_else(|| dbf(offset, DecodeErrorKind::MissingMemoFile))?;
                let header = memo_header.ok_or_else(|| dbf(offset, DecodeErrorKind::MissingMemoFile))?;
                Some(decode_memo(bytes, header, block_number, limits)?)
            };
            DbfValue::Memo { block_number, block, binary: field.flags & 4 != 0 }
        },
    };
    Ok(DbfCell { byte_offset: offset, raw, value })
}

fn decimal(raw: &[u8], declared_scale: u8, offset: usize) -> Result<Option<ExactDecimal>, DecodeError> {
    let token = trim_spaces(raw);
    if token.is_empty() { return Ok(None); }
    let (negative, digits) = match token[0] {
        b'-' => (true, &token[1..]),
        b'+' => (false, &token[1..]),
        _ => (false, token),
    };
    let mut coefficient = 0i128;
    let mut seen_point = false;
    let mut seen_digit = false;
    let mut scale = 0u8;
    for byte in digits {
        if *byte == b'.' && !seen_point { seen_point = true; continue; }
        if !byte.is_ascii_digit() {
            return Err(dbf(offset, DecodeErrorKind::InvalidValue("expected a fixed-point decimal token")));
        }
        seen_digit = true;
        coefficient = coefficient.checked_mul(10).and_then(|v| v.checked_add(i128::from(byte - b'0')))
            .ok_or_else(|| dbf(offset, DecodeErrorKind::InvalidValue("decimal coefficient overflow")))?;
        if seen_point { scale += 1; }
    }
    if !seen_digit || scale > declared_scale {
        return Err(dbf(offset, DecodeErrorKind::InvalidValue("decimal precision disagrees with field declaration")));
    }
    if negative { coefficient = -coefficient; }
    Ok(Some(ExactDecimal { coefficient, scale }))
}

fn trim_spaces(mut bytes: &[u8]) -> &[u8] {
    while bytes.first() == Some(&b' ') { bytes = &bytes[1..]; }
    while bytes.last() == Some(&b' ') { bytes = &bytes[..bytes.len() - 1]; }
    bytes
}

fn decode_fpt_header(bytes: &[u8], limits: DbfLimits) -> Result<FptHeader<'_>, DecodeError> {
    use DecodeErrorKind as E;
    limit(bytes.len(), limits.max_fpt_bytes, InputFile::Fpt, 0, Resource::FptBytes)?;
    let raw = slice(bytes, 0, 512, InputFile::Fpt)?;
    let next_free_block = u32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]]);
    let block_size = u16::from_be_bytes([raw[6], raw[7]]);
    if block_size == 0 { return Err(fpt(6, E::BadHeader("zero memo block size"))); }
    if u64::from(next_free_block) * u64::from(block_size) < 512 {
        return Err(fpt(0, E::BadHeader("next-free block overlaps FPT header")));
    }
    Ok(FptHeader { next_free_block, block_size, raw })
}

fn decode_memo<'a>(
    bytes: &'a [u8], header: FptHeader<'a>, block_number: u32, limits: DbfLimits,
) -> Result<MemoBlock<'a>, DecodeError> {
    use DecodeErrorKind as E;
    let wide_offset = u64::from(block_number) * u64::from(header.block_size);
    let offset = usize::try_from(wide_offset)
        .map_err(|_| fpt(0, E::ResourceLimit(Resource::AddressSpace)))?;
    if block_number >= header.next_free_block
        || offset < 512
        || (header.block_size > 1 && header.block_size.is_multiple_of(2) && !offset.is_multiple_of(2))
    {
        return Err(fpt(offset, E::InvalidMemoReference));
    }
    let raw_header = slice(bytes, offset, 8, InputFile::Fpt)?;
    let signature = u32::from_be_bytes([raw_header[0], raw_header[1], raw_header[2], raw_header[3]]);
    if signature != 1 { return Err(fpt(offset, E::UnsupportedMemoType(signature))); }
    let length = u32::from_be_bytes([raw_header[4], raw_header[5], raw_header[6], raw_header[7]]);
    let payload_len = usize::try_from(length)
        .map_err(|_| fpt(offset + 4, E::ResourceLimit(Resource::AddressSpace)))?;
    limit(payload_len, limits.max_memo_bytes, InputFile::Fpt, offset + 4, Resource::MemoBytes)?;
    let allocated_end = u64::from(header.next_free_block) * u64::from(header.block_size);
    if wide_offset + 8 + u64::from(length) > allocated_end {
        return Err(fpt(offset + 4, E::InvalidMemoReference));
    }
    let payload_offset = offset.checked_add(8)
        .ok_or_else(|| fpt(offset, E::ResourceLimit(Resource::AddressSpace)))?;
    let payload = slice(bytes, payload_offset, payload_len, InputFile::Fpt)?;
    Ok(MemoBlock { block_number, byte_offset: offset, signature, length, raw_header, bytes: payload })
}

fn limit(value: usize, bound: usize, file: InputFile, offset: usize, resource: Resource) -> Result<(), DecodeError> {
    if value > bound { Err(DecodeError { file, offset, kind: DecodeErrorKind::ResourceLimit(resource) }) }
    else { Ok(()) }
}

fn slice(bytes: &[u8], offset: usize, length: usize, file: InputFile) -> Result<&[u8], DecodeError> {
    let end = offset.checked_add(length).ok_or(DecodeError {
        file, offset, kind: DecodeErrorKind::ResourceLimit(Resource::AddressSpace),
    })?;
    bytes.get(offset..end).ok_or(DecodeError { file, offset, kind: DecodeErrorKind::Truncated })
}

fn dbf(offset: usize, kind: DecodeErrorKind) -> DecodeError { DecodeError { file: InputFile::Dbf, offset, kind } }
fn fpt(offset: usize, kind: DecodeErrorKind) -> DecodeError { DecodeError { file: InputFile::Fpt, offset, kind } }
