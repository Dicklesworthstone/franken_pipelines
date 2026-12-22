use super::*;
use Column::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecordType {
    Header,
    Detail,
    Agent,
    Point,
    Footnote,
    Flat,
}
impl RecordType {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Header => "H",
            Self::Detail => "D",
            Self::Agent => "A",
            Self::Point => "P",
            Self::Footnote => "F",
            Self::Flat => "flat",
        }
    }
}

/// One reported row. Indexing starts at one in the raw file, including
/// the column heading of a flat export. No synthetic path multiplication.
pub struct Record {
    pub(super) kind: RecordType,
    pub(super) index: u64,
    pub(super) span: Range<usize>,
    pub(super) detail: Option<u64>,
    pub(super) values: BTreeMap<Column, String>,
}
impl Record {
    pub fn index(&self) -> u64 {
        self.index
    }
    pub fn span(&self) -> Range<usize> {
        self.span.clone()
    }
    pub fn kind(&self) -> RecordType {
        self.kind
    }
    pub fn detail_row(&self) -> Option<u64> {
        self.detail
    }
    pub fn structured(&self, column: Column) -> Option<&str> {
        if column.free_text() {
            return None;
        }
        self.values.get(&column).map(String::as_str)
    }
    pub fn unknown(&self, column: Column) -> bool {
        !self.values.contains_key(&column)
    }
    pub fn unknown_fields(&self) -> impl Iterator<Item = Column> + '_ {
        Column::ALL.iter().copied().filter(|&k| self.unknown(k))
    }
}
pub struct Index<'a> {
    pub(super) bytes: &'a [u8],
    pub(super) scope: IndexScope,
    pub(super) layout: Digest,
    pub(super) source: SourceSha256,
    pub(super) rows: Vec<Record>,
}
impl Index<'_> {
    pub fn source(&self) -> SourceSha256 {
        self.source
    }
    pub fn rows(&self) -> &[Record] {
        &self.rows
    }
    pub fn scope(&self) -> &IndexScope {
        &self.scope
    }
    pub fn layout(&self) -> Digest {
        self.layout
    }
}

/// A bounded physical range for each logical record. Quoted line breaks
/// belong to the same flat record. FERC tab rows have no CSV quoting.
fn next_row(
    text: &str,
    at: &mut usize,
    delim: u8,
    quoted: bool,
) -> Result<(Range<usize>, Vec<String>)> {
    let bytes = text.as_bytes();
    let first = *at;
    let mut out = Vec::new();
    loop {
        if out.len() >= Column::ALL.len() || *at - first > MAX_ROW_BYTES {
            return Err(Error::Drift);
        }
        let start = *at;
        let value = if quoted && bytes.get(start) == Some(&b'"') {
            *at += 1;
            loop {
                let c = *bytes.get(*at).ok_or(Error::Drift)?;
                *at += 1;
                if *at - first > MAX_ROW_BYTES {
                    return Err(Error::Drift);
                }
                if c == b'"' {
                    if bytes.get(*at) != Some(&b'"') {
                        break;
                    }
                    *at += 1;
                }
            }
            text[start + 1..*at - 1].replace("\"\"", "\"")
        } else {
            while let Some(&c) = bytes.get(*at) {
                if c == delim || matches!(c, b'\r' | b'\n') {
                    break;
                }
                if quoted && c == b'"' || *at - first >= MAX_ROW_BYTES {
                    return Err(Error::Drift);
                }
                *at += 1;
            }
            text[start..*at].to_owned()
        };
        if value
            .chars()
            .any(|v| v.is_control() && !matches!(v, '\t' | '\n' | '\r'))
        {
            return Err(Error::Drift);
        }
        out.push(value);
        let end = *at;
        if end - first > MAX_ROW_BYTES {
            return Err(Error::Drift);
        }
        match bytes.get(*at).copied() {
            Some(b) if b == delim => {
                *at += 1;
                continue;
            }
            Some(b'\r') if bytes.get(*at + 1) == Some(&b'\n') => *at += 2,
            Some(b'\n') => *at += 1,
            None => {}
            _ => return Err(Error::Drift),
        }
        if first == end {
            return Err(Error::Drift);
        }
        return Ok((first..end, out));
    }
}

fn digits(s: &str, n: usize) -> bool {
    !s.is_empty() && s.len() <= n && s.as_bytes().iter().all(u8::is_ascii_digit)
}
fn valid(field: Column, value: &str, flat: bool) -> bool {
    if field.free_text() {
        return true;
    }
    match field {
        Unit | StorageUnit => {
            matches!(value, "B" | "F" | "T") || flat && matches!(value, "MMBtu" | "Dth" | "Mcf")
        }
        ShipperId => digits(value, 17),
        Mdq | Msq => {
            digits(value, 15)
                || flat
                    && value
                        .split_once('.')
                        .is_some_and(|(w, f)| digits(w, 15) && digits(f, 9))
        }
        EvergreenDays => digits(value, 5),
        NoteId => digits(value, 3),
        Revision => matches!(value, "O" | "R"),
        PointType => matches!(value, "M2" | "MQ" | "MV" | "S8" | "S9" | "SB" | "IJ" | "WR"),
        Qualifier => value == "95",
        AgentAffiliate | Affiliate | Negotiated => matches!(value, "Y" | "N"),
        Filed | Effective | Expiration | Quarter => date(value).is_ok(),
        Cid => value.len() == 7 && value.strip_prefix('C').is_some_and(|v| digits(v, 6)),
        Location | Contract | Schedule => {
            value.len() <= if field == Location { 17 } else { 30 }
                && value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b" -._/()".contains(&b))
        }
        _ => false,
    }
}
fn fields(
    columns: &[Column],
    raw: impl Iterator<Item = String>,
    kind: RecordType,
) -> Result<BTreeMap<Column, String>> {
    let mut out = BTreeMap::new();
    for (&col, value) in columns.iter().zip(raw) {
        if value.trim().is_empty() {
            continue;
        }
        if !valid(col, &value, kind == RecordType::Flat) || out.insert(col, value).is_some() {
            return Err(Error::Drift);
        }
    }
    Ok(out)
}
fn same_scope(scope: &IndexScope, cells: &BTreeMap<Column, String>) -> Result<()> {
    if cells.get(&Cid).map(String::as_str) != Some(scope.cid())
        || cells.get(&Quarter).and_then(|v| date(v).ok()) != Some(scope.quarter())
    {
        return Err(Error::OutOfScope);
    }
    Ok(())
}

/// Byte-preserving ingestion. Blank cells remain unknown. HDAPF detail
/// relationships use the physical detail index, never a contract id join.
pub fn parse<'a>(raw: &'a [u8], scope: &IndexScope, layout: &Layout) -> Result<Index<'a>> {
    if raw.is_empty() || raw.len() > fpline_claim::MAX_UNTRUSTED_CAPTURE_BYTES {
        return Err(Error::Drift);
    }
    let text = std::str::from_utf8(raw).map_err(|_| Error::Drift)?;
    let mut at = if text.starts_with('\u{feff}') { 3 } else { 0 };
    let mut rows = Vec::new();
    let mut detail = None;
    let mut points = false;
    let mut notes = false;
    let mut units = BTreeMap::new();
    let (delimiter, heading) = match layout {
        Layout::Form549B => (b'\t', None),
        Layout::Flat(map) => {
            let d = map.delimiter.byte();
            let (_, head) = next_row(text, &mut at, d, true)?;
            (d, Some(map.bind(&head)?))
        }
    };
    while at < raw.len() {
        if rows.len() >= ROW_LIMIT {
            return Err(Error::Drift);
        }
        let index = rows.len() as u64 + 1 + u64::from(heading.is_some());
        let (span, cells) = next_row(text, &mut at, delimiter, heading.is_some())?;
        let (kind, columns, skip) = if let Some(head) = &heading {
            (RecordType::Flat, head.as_slice(), 0)
        } else {
            use layout::{AGENT, DETAIL, HEADER, NOTE, POINT};
            let (kind, cols) = match cells.first().map(String::as_str) {
                Some("H") if index == 1 => (RecordType::Header, HEADER),
                Some("D") if index > 1 && !notes => {
                    detail = Some(index);
                    points = false;
                    (RecordType::Detail, DETAIL)
                }
                Some("A") if detail.is_some() && !points && !notes => (RecordType::Agent, AGENT),
                Some("P") if detail.is_some() && !notes => {
                    points = true;
                    (RecordType::Point, POINT)
                }
                Some("F") if detail.is_some() => {
                    notes = true;
                    (RecordType::Footnote, NOTE)
                }
                _ => return Err(Error::Drift),
            };
            (kind, cols, 1)
        };
        if cells.len() != columns.len() + skip {
            return Err(Error::Drift);
        }
        let mut values = fields(columns, cells.into_iter().skip(skip), kind)?;
        if values.is_empty() {
            return Err(Error::Drift);
        }
        let parent = match kind {
            RecordType::Header => {
                same_scope(scope, &values)?;
                for field in [Unit, StorageUnit] {
                    if let Some(value) = values.get(&field) {
                        units.insert(field, value.clone());
                    }
                }
                None
            }
            RecordType::Flat => {
                same_scope(scope, &values)?;
                None
            }
            RecordType::Detail | RecordType::Point => {
                for (&unit, v) in &units {
                    values.insert(unit, v.clone());
                }
                if kind == RecordType::Point && !values.contains_key(&PointType) {
                    return Err(Error::Drift);
                }
                if kind == RecordType::Point {
                    // Only explicit receipt and delivery codes have a
                    // direction. Segment and storage codes stay as posted.
                    let direction = match values.get(&PointType).map(String::as_str) {
                        Some("M2") => Some(Receipt),
                        Some("MQ") => Some(Delivery),
                        _ => None,
                    };
                    if let (Some(key), Some(name)) = (direction, values.get(&Point).cloned()) {
                        values.insert(key, name);
                    }
                    detail
                } else {
                    None
                }
            }
            RecordType::Agent => detail,
            RecordType::Footnote => {
                if !values.contains_key(&NoteId) {
                    return Err(Error::Drift);
                }
                None
            }
        };
        rows.push(Record {
            index,
            kind,
            span,
            detail: parent,
            values,
        });
    }
    if rows.is_empty() || (heading.is_none() && detail.is_none()) {
        return Err(Error::Drift);
    }
    Ok(Index {
        bytes: raw,
        scope: scope.clone(),
        layout: layout.fingerprint()?,
        source: sha(raw)?,
        rows,
    })
}
