#![forbid(unsafe_code)]

//! Shared std-only TOML reader (`tables`, `[[array_tables]]`, dotted keys, inline tables,
//! multiline arrays, basic/literal/multiline strings, ints/hex, finite floats, bools)
//! promoted from `check_scaffold::toml_lite` (`fpl-nbol`, §42.3 budget discipline).

use std::collections::BTreeMap;

const MAX_DEPTH: usize = 32;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Str(String),
    Bool(bool),
    Int(i64),
    Float(f64),
    Array(Vec<Value>),
    Table(BTreeMap<String, Value>),
}

impl Value {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Int(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i64> {
        self.as_i64()
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Float(f) if f.is_finite() => Some(*f),
            Self::Int(n) => Some(*n as f64),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Self::Array(arr) => Some(arr.as_slice()),
            _ => None,
        }
    }

    pub fn as_table(&self) -> Option<&BTreeMap<String, Value>> {
        match self {
            Self::Table(map) => Some(map),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    pub root: BTreeMap<String, Value>,
    pub had_multiline_string: bool,
}

pub fn parse(input: &str) -> Result<Document, String> {
    let mut p = Parser {
        bytes: input.as_bytes(),
        pos: 0,
        line: 1,
        had_multiline_string: false,
    };
    p.parse_document()
}

enum PathStep {
    TableKey(String),
    ArrayLast(String),
}

type TableIdentity = Vec<(String, Option<usize>)>;

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
    line: usize,
    had_multiline_string: bool,
}

impl<'a> Parser<'a> {
    fn err(&self, msg: &str) -> String {
        format!("toml parse error at line {}: {msg}", self.line)
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<u8> {
        self.bytes.get(self.pos + offset).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let b = self.peek()?;
        self.pos += 1;
        if b == b'\n' {
            self.line += 1;
        }
        Some(b)
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t')) {
            self.pos += 1;
        }
    }

    fn skip_comment_to_eol(&mut self) {
        if self.peek() == Some(b'#') {
            while let Some(b) = self.peek() {
                if b == b'\n' {
                    break;
                }
                self.pos += 1;
            }
        }
    }

    fn skip_ws_and_newlines(&mut self) {
        loop {
            self.skip_ws();
            match self.peek() {
                Some(b'#') => self.skip_comment_to_eol(),
                Some(b'\r') => {
                    self.pos += 1;
                    if self.peek() == Some(b'\n') {
                        self.pos += 1;
                        self.line += 1;
                    }
                }
                Some(b'\n') => {
                    self.pos += 1;
                    self.line += 1;
                }
                _ => break,
            }
        }
    }

    fn expect_line_end(&mut self) -> Result<(), String> {
        self.skip_ws();
        self.skip_comment_to_eol();
        match self.peek() {
            None => Ok(()),
            Some(b'\n') => {
                self.bump();
                Ok(())
            }
            Some(b'\r') => {
                self.pos += 1;
                if self.peek() == Some(b'\n') {
                    self.pos += 1;
                    self.line += 1;
                }
                Ok(())
            }
            Some(_) => Err(self.err("unexpected trailing token on line")),
        }
    }

    fn parse_document(&mut self) -> Result<Document, String> {
        if self.bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
            return Err(self.err("UTF-8 BOM is not permitted"));
        }
        let mut root: BTreeMap<String, Value> = BTreeMap::new();
        let mut current_path: Vec<PathStep> = Vec::new();
        let mut explicit_tables: Vec<TableIdentity> = Vec::new();

        loop {
            self.skip_ws_and_newlines();
            let Some(b) = self.peek() else { break };
            if b == b'[' {
                if self.peek_at(1) == Some(b'[') {
                    self.pos += 2;
                    let keys = self.parse_key_path()?;
                    self.skip_ws();
                    if self.peek() != Some(b']') || self.peek_at(1) != Some(b']') {
                        return Err(self.err("expected `]]` to close array-of-tables header"));
                    }
                    self.pos += 2;
                    self.expect_line_end()?;
                    current_path = self.open_array_table(&mut root, &keys)?;
                } else {
                    self.pos += 1;
                    let keys = self.parse_key_path()?;
                    self.skip_ws();
                    if self.peek() != Some(b']') {
                        return Err(self.err("expected `]` to close table header"));
                    }
                    self.pos += 1;
                    self.expect_line_end()?;
                    let (path, table_id) = self.open_table(&mut root, &keys)?;
                    if explicit_tables.contains(&table_id) {
                        return Err(self.err("duplicate table header"));
                    }
                    explicit_tables.push(table_id);
                    current_path = path;
                }
            } else {
                let keys = self.parse_key_path()?;
                self.skip_ws();
                if self.peek() != Some(b'=') {
                    return Err(self.err("expected `=` after key"));
                }
                self.pos += 1;
                self.skip_ws();
                let val = self.parse_value(0)?;
                self.expect_line_end()?;
                let target = resolve_table_mut(&mut root, &current_path)
                    .ok_or_else(|| self.err("internal table path resolution failure"))?;
                insert_dotted_key(target, &keys, val, self.line)?;
            }
        }

        Ok(Document {
            root,
            had_multiline_string: self.had_multiline_string,
        })
    }

    fn open_table(
        &self,
        root: &mut BTreeMap<String, Value>,
        keys: &[String],
    ) -> Result<(Vec<PathStep>, TableIdentity), String> {
        let mut cur = root;
        let mut path = Vec::with_capacity(keys.len());
        let mut table_id = Vec::with_capacity(keys.len());
        for (idx, k) in keys.iter().enumerate() {
            let is_last = idx + 1 == keys.len();
            let entry = cur.entry(k.clone()).or_insert_with(|| Value::Table(BTreeMap::new()));
            match entry {
                Value::Table(map) => {
                    path.push(PathStep::TableKey(k.clone()));
                    table_id.push((k.clone(), None));
                    cur = map;
                }
                Value::Array(arr) if !is_last => {
                    let elem_idx = arr.len().checked_sub(1);
                    let Some(Value::Table(map)) = arr.last_mut() else {
                        return Err(self.err("cannot navigate into non-table array"));
                    };
                    path.push(PathStep::ArrayLast(k.clone()));
                    table_id.push((k.clone(), elem_idx));
                    cur = map;
                }
                _ => return Err(self.err("table header conflicts with existing non-table key")),
            }
        }
        Ok((path, table_id))
    }

    fn open_array_table(&self, root: &mut BTreeMap<String, Value>, keys: &[String]) -> Result<Vec<PathStep>, String> {
        let mut cur = root;
        let mut path = Vec::with_capacity(keys.len());
        for (idx, k) in keys.iter().enumerate() {
            if idx + 1 == keys.len() {
                let entry = cur.entry(k.clone()).or_insert_with(|| Value::Array(Vec::new()));
                let Value::Array(arr) = entry else {
                    return Err(self.err("array-of-tables conflicts with non-array key"));
                };
                arr.push(Value::Table(BTreeMap::new()));
                path.push(PathStep::ArrayLast(k.clone()));
                return Ok(path);
            }
            let entry = cur.entry(k.clone()).or_insert_with(|| Value::Table(BTreeMap::new()));
            match entry {
                Value::Table(map) => {
                    path.push(PathStep::TableKey(k.clone()));
                    cur = map;
                }
                Value::Array(arr) => {
                    let Some(Value::Table(map)) = arr.last_mut() else {
                        return Err(self.err("cannot navigate into non-table array"));
                    };
                    path.push(PathStep::ArrayLast(k.clone()));
                    cur = map;
                }
                _ => return Err(self.err("array-of-tables path conflicts with non-table key")),
            }
        }
        Err(self.err("empty array-of-tables header"))
    }

    fn parse_key_path(&mut self) -> Result<Vec<String>, String> {
        let mut parts = Vec::new();
        loop {
            self.skip_ws();
            parts.push(self.parse_single_key()?);
            self.skip_ws();
            if self.peek() == Some(b'.') {
                self.pos += 1;
            } else {
                break;
            }
        }
        if parts.is_empty() {
            return Err(self.err("expected key"));
        }
        Ok(parts)
    }

    fn parse_single_key(&mut self) -> Result<String, String> {
        match self.peek() {
            Some(b'"') => self.parse_basic_string(),
            Some(b'\'') => self.parse_literal_string(),
            Some(_) => {
                let start = self.pos;
                while let Some(b) = self.peek() {
                    if b.is_ascii_alphanumeric() || b == b'_' || b == b'-' {
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
                if self.pos == start {
                    return Err(self.err("invalid bare key"));
                }
                std::str::from_utf8(&self.bytes[start..self.pos])
                    .map(str::to_owned)
                    .map_err(|_| self.err("invalid UTF-8 in key"))
            }
            None => Err(self.err("unexpected end of input while parsing key")),
        }
    }

    fn parse_value(&mut self, depth: usize) -> Result<Value, String> {
        if depth > MAX_DEPTH {
            return Err(self.err("maximum nesting depth exceeded"));
        }
        self.skip_ws();
        match self.peek() {
            Some(b'"') => {
                if self.peek_at(1) == Some(b'"') && self.peek_at(2) == Some(b'"') {
                    self.had_multiline_string = true;
                    Ok(Value::Str(self.parse_multiline_basic_string()?))
                } else {
                    Ok(Value::Str(self.parse_basic_string()?))
                }
            }
            Some(b'\'') => {
                if self.peek_at(1) == Some(b'\'') && self.peek_at(2) == Some(b'\'') {
                    self.had_multiline_string = true;
                    Ok(Value::Str(self.parse_multiline_literal_string()?))
                } else {
                    Ok(Value::Str(self.parse_literal_string()?))
                }
            }
            Some(b'[') => self.parse_array(depth + 1),
            Some(b'{') => self.parse_inline_table(depth + 1),
            Some(b't') if self.starts_with_keyword(b"true") => {
                self.pos += 4;
                Ok(Value::Bool(true))
            }
            Some(b'f') if self.starts_with_keyword(b"false") => {
                self.pos += 5;
                Ok(Value::Bool(false))
            }
            Some(b'+' | b'-' | b'0'..=b'9') => self.parse_number(),
            _ => Err(self.err("expected TOML value")),
        }
    }

    fn starts_with_keyword(&self, kw: &[u8]) -> bool {
        if !self.bytes[self.pos..].starts_with(kw) {
            return false;
        }
        match self.bytes.get(self.pos + kw.len()) {
            None => true,
            Some(&b) => matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b',' | b']' | b'}' | b'#'),
        }
    }

    fn parse_basic_string(&mut self) -> Result<String, String> {
        self.pos += 1;
        let mut out = String::new();
        while let Some(b) = self.peek() {
            match b {
                b'"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                b'\n' | b'\r' => return Err(self.err("newline in single-line basic string")),
                b'\\' => {
                    self.pos += 1;
                    out.push(self.parse_escape()?);
                }
                _ => out.push(self.next_utf8_char()?),
            }
        }
        Err(self.err("unterminated basic string"))
    }

    fn parse_multiline_basic_string(&mut self) -> Result<String, String> {
        self.pos += 3;
        if self.peek() == Some(b'\r') && self.peek_at(1) == Some(b'\n') {
            self.pos += 2;
            self.line += 1;
        } else if self.peek() == Some(b'\n') {
            self.pos += 1;
            self.line += 1;
        }
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            if self.peek() == Some(b'"') && self.peek_at(1) == Some(b'"') && self.peek_at(2) == Some(b'"') {
                self.pos += 3;
                return Ok(out);
            }
            if self.peek() == Some(b'\\') {
                self.pos += 1;
                if matches!(self.peek(), Some(b'\n' | b'\r')) {
                    while matches!(self.peek(), Some(b' ' | b'\t' | b'\r' | b'\n')) {
                        self.bump();
                    }
                } else {
                    out.push(self.parse_escape()?);
                }
            } else {
                let ch = self.next_utf8_char()?;
                if ch == '\n' {
                    self.line += 1;
                }
                out.push(ch);
            }
        }
        Err(self.err("unterminated multiline basic string"))
    }

    fn parse_literal_string(&mut self) -> Result<String, String> {
        self.pos += 1;
        let start = self.pos;
        while let Some(b) = self.peek() {
            match b {
                b'\'' => {
                    let s = std::str::from_utf8(&self.bytes[start..self.pos])
                        .map_err(|_| self.err("invalid UTF-8 in literal string"))?
                        .to_owned();
                    self.pos += 1;
                    return Ok(s);
                }
                b'\n' | b'\r' => return Err(self.err("newline in single-line literal string")),
                _ => self.pos += 1,
            }
        }
        Err(self.err("unterminated literal string"))
    }

    fn parse_multiline_literal_string(&mut self) -> Result<String, String> {
        self.pos += 3;
        if self.peek() == Some(b'\r') && self.peek_at(1) == Some(b'\n') {
            self.pos += 2;
            self.line += 1;
        } else if self.peek() == Some(b'\n') {
            self.pos += 1;
            self.line += 1;
        }
        let start = self.pos;
        while self.pos < self.bytes.len() {
            if self.peek() == Some(b'\'') && self.peek_at(1) == Some(b'\'') && self.peek_at(2) == Some(b'\'') {
                let s = std::str::from_utf8(&self.bytes[start..self.pos])
                    .map_err(|_| self.err("invalid UTF-8 in multiline literal string"))?
                    .to_owned();
                self.pos += 3;
                return Ok(s);
            }
            if self.peek() == Some(b'\n') {
                self.line += 1;
            }
            self.pos += 1;
        }
        Err(self.err("unterminated multiline literal string"))
    }

    fn parse_escape(&mut self) -> Result<char, String> {
        let Some(esc) = self.bump() else {
            return Err(self.err("unexpected end of input in string escape"));
        };
        match esc {
            b'b' => Ok('\u{0008}'),
            b't' => Ok('\t'),
            b'n' => Ok('\n'),
            b'f' => Ok('\u{000C}'),
            b'r' => Ok('\r'),
            b'"' => Ok('"'),
            b'\\' => Ok('\\'),
            b'u' => self.parse_unicode_escape(4),
            b'U' => self.parse_unicode_escape(8),
            _ => Err(self.err("unknown escape sequence in string")),
        }
    }

    fn parse_unicode_escape(&mut self, digits: usize) -> Result<char, String> {
        if self.pos + digits > self.bytes.len() {
            return Err(self.err("truncated unicode escape"));
        }
        let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + digits])
            .map_err(|_| self.err("invalid UTF-8 in unicode escape"))?;
        self.pos += digits;
        let code = u32::from_str_radix(hex, 16).map_err(|_| self.err("invalid hex in unicode escape"))?;
        char::from_u32(code).ok_or_else(|| self.err("invalid unicode scalar value"))
    }

    fn next_utf8_char(&mut self) -> Result<char, String> {
        let rest = std::str::from_utf8(&self.bytes[self.pos..])
            .map_err(|_| self.err("invalid UTF-8 sequence"))?;
        let ch = rest.chars().next().ok_or_else(|| self.err("unexpected end of input"))?;
        self.pos += ch.len_utf8();
        Ok(ch)
    }

    fn parse_number(&mut self) -> Result<Value, String> {
        let start = self.pos;
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b',' | b']' | b'}' | b'#') {
                break;
            }
            self.pos += 1;
        }
        let raw = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| self.err("invalid UTF-8 in number"))?;
        if raw.starts_with('_') || raw.ends_with('_') || raw.contains("__") {
            return Err(self.err("invalid underscore placement in number"));
        }
        let cleaned = raw.replace('_', "");
        if let Some(hex) = cleaned.strip_prefix("0x") {
            let n = i64::from_str_radix(hex, 16).map_err(|_| self.err("invalid hex integer literal"))?;
            return Ok(Value::Int(n));
        }
        if cleaned.contains('.') || cleaned.contains('e') || cleaned.contains('E') {
            let f = cleaned.parse::<f64>().map_err(|_| self.err("invalid float literal"))?;
            if f.is_finite() {
                return Ok(Value::Float(f));
            }
            return Err(self.err("non-finite float literal"));
        }
        let n = cleaned.parse::<i64>().map_err(|_| self.err("invalid integer literal"))?;
        Ok(Value::Int(n))
    }

    fn parse_array(&mut self, depth: usize) -> Result<Value, String> {
        self.pos += 1;
        let mut items = Vec::new();
        loop {
            self.skip_ws_and_newlines();
            if self.peek() == Some(b']') {
                self.pos += 1;
                return Ok(Value::Array(items));
            }
            items.push(self.parse_value(depth)?);
            self.skip_ws_and_newlines();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Value::Array(items));
                }
                _ => return Err(self.err("expected `,` or `]` in array")),
            }
        }
    }

    fn parse_inline_table(&mut self, depth: usize) -> Result<Value, String> {
        self.pos += 1;
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Value::Table(map));
        }
        loop {
            self.skip_ws();
            if self.peek() == Some(b'}') {
                self.pos += 1;
                return Ok(Value::Table(map));
            }
            let keys = self.parse_key_path()?;
            self.skip_ws();
            if self.peek() != Some(b'=') {
                return Err(self.err("expected `=` in inline table"));
            }
            self.pos += 1;
            self.skip_ws();
            let val = self.parse_value(depth)?;
            insert_dotted_key(&mut map, &keys, val, self.line)?;
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Value::Table(map));
                }
                _ => return Err(self.err("expected `,` or `}` in inline table")),
            }
        }
    }
}

fn resolve_table_mut<'a>(
    root: &'a mut BTreeMap<String, Value>,
    path: &[PathStep],
) -> Option<&'a mut BTreeMap<String, Value>> {
    let mut cur = root;
    for step in path {
        match step {
            PathStep::TableKey(k) => match cur.get_mut(k)? {
                Value::Table(m) => cur = m,
                _ => return None,
            },
            PathStep::ArrayLast(k) => match cur.get_mut(k)? {
                Value::Array(arr) => match arr.last_mut()? {
                    Value::Table(m) => cur = m,
                    _ => return None,
                },
                _ => return None,
            },
        }
    }
    Some(cur)
}

fn insert_dotted_key(
    table: &mut BTreeMap<String, Value>,
    keys: &[String],
    val: Value,
    line: usize,
) -> Result<(), String> {
    let mut cur = table;
    for (idx, k) in keys.iter().enumerate() {
        if idx + 1 == keys.len() {
            if cur.contains_key(k) {
                return Err(format!("toml parse error at line {line}: duplicate key"));
            }
            cur.insert(k.clone(), val);
            return Ok(());
        }
        let entry = cur.entry(k.clone()).or_insert_with(|| Value::Table(BTreeMap::new()));
        match entry {
            Value::Table(m) => cur = m,
            _ => return Err(format!("toml parse error at line {line}: dotted key conflicts with non-table value")),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_lite_parses_tables_floats_hex_and_arrays() {
        let doc = parse(
            "schema = 1\nkloc = 8.5\nmask = 0x10\n[inline]\nopt = { a = true, b = [\"x\", \"y\"] }\n[[row]]\nname = 'lit'\n",
        )
        .expect("parse TOML");
        assert!(!doc.had_multiline_string);
        assert_eq!(doc.root.get("schema").and_then(Value::as_i64), Some(1));
        assert_eq!(doc.root.get("kloc").and_then(Value::as_f64), Some(8.5));
        assert_eq!(doc.root.get("mask").and_then(Value::as_i64), Some(16));
        assert_eq!(
            doc.root
                .get("row")
                .and_then(Value::as_array)
                .and_then(|a| a[0].as_table())
                .and_then(|t| t.get("name"))
                .and_then(Value::as_str),
            Some("lit")
        );
    }

    #[test]
    fn toml_lite_rejects_bom_and_duplicate_keys() {
        assert!(parse("\u{feff}a = 1\n").is_err());
        assert!(parse("a = 1\na = 2\n").is_err());
        assert!(parse("[t]\na = 1\n[t]\nb = 2\n").is_err());
        let ml = parse("s = \"\"\"\nhello\n\"\"\"\n").expect("multiline string parses");
        assert!(ml.had_multiline_string);
        let arr_sub = parse(
            "[[profile]]\nid = \"a\"\n[profile.features]\nx = [\"1\"]\n\
             [[profile]]\nid = \"b\"\n[profile.features]\ny = [\"2\"]\n",
        )
        .expect("subtables under distinct [[array]] entries must parse");
        assert_eq!(arr_sub.root.get("profile").and_then(Value::as_array).map(<[Value]>::len), Some(2));
        assert!(parse("[[profile]]\n[profile.features]\nx = 1\n[profile.features]\ny = 2\n").is_err());
    }
}
