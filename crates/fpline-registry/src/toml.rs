//! Bounded registry TOML profile: bare top-level keys, [[rows]], strings,
//! decimal integers, booleans, arrays and inline tables. Unsupported TOML
//! syntax refuses instead of being approximately interpreted.
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_DEPTH: usize = 16;
const MAX_VALUES: usize = 100_000;
const MAX_STRING: usize = 16_384;
pub(crate) type Table = BTreeMap<String, Value>;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Value {
    Str(String),
    Int(i64),
    Bool(bool),
    Array(Vec<Value>),
    Table(Table),
}

pub(crate) fn parse(text: &str) -> Result<Table, String> {
    if text.len() > MAX_BYTES {
        return Err("registry exceeds the 4 MiB bound".into());
    }
    if text.starts_with('\u{feff}') {
        return Err("UTF-8 BOM is not permitted".into());
    }
    Parser {
        text,
        pos: 0,
        line: 1,
        values: 0,
    }
    .document()
}
struct Parser<'a> {
    text: &'a str,
    pos: usize,
    line: usize,
    values: usize,
}
impl Parser<'_> {
    fn error(&self, message: &str) -> String {
        format!("line {}: {message}", self.line)
    }
    fn byte(&self) -> Option<u8> {
        self.text.as_bytes().get(self.pos).copied()
    }
    fn white(&mut self) {
        while matches!(self.byte(), Some(b' ' | b'\t')) {
            self.pos += 1;
        }
    }
    fn comment(&mut self) -> Result<(), String> {
        if self.byte() == Some(b'#') {
            while let Some(b) = self.byte() {
                if matches!(b, b'\r' | b'\n') {
                    break;
                }
                if b < 32 && b != b'\t' || b == 127 {
                    return Err(self.error("control character in comment"));
                }
                self.pos += 1;
            }
        }
        Ok(())
    }
    fn newline(&mut self) -> Result<bool, String> {
        if self.byte() == Some(b'\r') {
            self.pos += 1;
            if self.byte() != Some(b'\n') {
                return Err(self.error("bare carriage return"));
            }
        }
        if self.byte() == Some(b'\n') {
            self.pos += 1;
            self.line += 1;
            Ok(true)
        } else {
            Ok(false)
        }
    }
    fn space_lines(&mut self) -> Result<(), String> {
        loop {
            self.white();
            self.comment()?;
            if !self.newline()? {
                return Ok(());
            }
        }
    }
    fn end_line(&mut self) -> Result<(), String> {
        self.white();
        self.comment()?;
        if self.byte().is_none() || self.newline()? {
            Ok(())
        } else {
            Err(self.error("unexpected trailing token"))
        }
    }
    fn consume(&mut self, b: u8, message: &str) -> Result<(), String> {
        if self.byte() == Some(b) {
            self.pos += 1;
            Ok(())
        } else {
            Err(self.error(message))
        }
    }
    fn key(&mut self) -> Result<String, String> {
        let start = self.pos;
        while self
            .byte()
            .is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            self.pos += 1;
        }
        if self.pos == start || self.pos - start > 128 {
            return Err(self.error("expected bare key of 1..128 bytes"));
        }
        Ok(self.text[start..self.pos].to_owned())
    }
    fn count(&mut self) -> Result<(), String> {
        self.values += 1;
        if self.values > MAX_VALUES {
            Err(self.error("too many values"))
        } else {
            Ok(())
        }
    }
    fn document(&mut self) -> Result<Table, String> {
        let mut root = Table::new();
        let mut array_headers = BTreeSet::new();
        let mut current: Option<String> = None;
        loop {
            self.space_lines()?;
            if self.byte().is_none() {
                return Ok(root);
            }
            if self.byte() == Some(b'[') {
                self.pos += 1;
                self.consume(
                    b'[',
                    "only [[row]] headers are supported; use inline tables for records",
                )?;
                self.white();
                let name = self.key()?;
                self.white();
                self.consume(b']', "expected ]] after row name")?;
                self.consume(b']', "expected ]] after row name")?;
                self.end_line()?;
                if !array_headers.contains(&name) && root.contains_key(&name) {
                    return Err(self.error("row header cannot extend a previously defined value"));
                }
                array_headers.insert(name.clone());
                let Value::Array(rows) = root
                    .entry(name.clone())
                    .or_insert_with(|| Value::Array(Vec::new()))
                else {
                    return Err(self.error("row header conflicts with value"));
                };
                self.count()?;
                rows.push(Value::Table(Table::new()));
                current = Some(name);
            } else {
                let key = self.key()?;
                self.white();
                self.consume(b'=', "expected = after key; dotted keys are unsupported")?;
                self.white();
                let value = self.value(0)?;
                self.end_line()?;
                let target = if let Some(name) = &current {
                    match root.get_mut(name) {
                        Some(Value::Array(rows)) => match rows.last_mut() {
                            Some(Value::Table(row)) => row,
                            _ => return Err(self.error("invalid row")),
                        },
                        _ => return Err(self.error("invalid row header")),
                    }
                } else {
                    &mut root
                };
                if target.insert(key.clone(), value).is_some() {
                    return Err(self.error(&format!("duplicate key {key}")));
                }
            }
        }
    }
    fn value(&mut self, depth: usize) -> Result<Value, String> {
        if depth > MAX_DEPTH {
            return Err(self.error("maximum nesting depth exceeded"));
        }
        self.count()?;
        match self.byte() {
            Some(b'"' | b'\'') => self.string().map(Value::Str),
            Some(b'[') => self.array(depth + 1),
            Some(b'{') => self.table(depth + 1),
            Some(b'+' | b'-' | b'0'..=b'9') => self.integer().map(Value::Int),
            Some(b't') if self.text[self.pos..].starts_with("true") => {
                self.pos += 4;
                Ok(Value::Bool(true))
            }
            Some(b'f') if self.text[self.pos..].starts_with("false") => {
                self.pos += 5;
                Ok(Value::Bool(false))
            }
            _ => {
                Err(self.error("expected string, decimal integer, boolean, array or inline table"))
            }
        }
    }
    fn integer(&mut self) -> Result<i64, String> {
        let start = self.pos;
        if matches!(self.byte(), Some(b'+' | b'-')) {
            self.pos += 1;
        }
        let digits = self.pos;
        while self.byte().is_some_and(|b| b.is_ascii_digit()) {
            self.pos += 1;
        }
        if self.pos == digits || self.pos - digits > 1 && self.text.as_bytes()[digits] == b'0' {
            return Err(self.error("invalid decimal integer"));
        }
        self.text[start..self.pos]
            .parse()
            .map_err(|_| self.error("integer out of i64 range; exact rationals use strings"))
    }
    fn string(&mut self) -> Result<String, String> {
        let quote = self.byte().ok_or_else(|| self.error("missing string"))?;
        self.pos += 1;
        let mut result = String::new();
        loop {
            let b = self
                .byte()
                .ok_or_else(|| self.error("unterminated string"))?;
            if b == quote {
                self.pos += 1;
                return Ok(result);
            }
            if b < 32 && b != b'\t' || b == 127 {
                return Err(self.error("unescaped control character or newline in string"));
            }
            if b == b'\\' && quote == b'"' {
                self.pos += 1;
                let esc = self
                    .byte()
                    .ok_or_else(|| self.error("unterminated escape"))?;
                self.pos += 1;
                result.push(match esc {
                    b'b' => '\u{08}',
                    b't' => '\t',
                    b'n' => '\n',
                    b'f' => '\u{0c}',
                    b'r' => '\r',
                    b'"' => '"',
                    b'\\' => '\\',
                    b'u' | b'U' => {
                        let digits = if esc == b'u' { 4 } else { 8 };
                        let bytes = self
                            .text
                            .as_bytes()
                            .get(self.pos..self.pos + digits)
                            .ok_or_else(|| self.error("truncated Unicode escape"))?;
                        if !bytes.iter().all(u8::is_ascii_hexdigit) {
                            return Err(self.error("invalid Unicode escape"));
                        }
                        let hex = &self.text[self.pos..self.pos + digits];
                        let code = u32::from_str_radix(hex, 16)
                            .map_err(|_| self.error("invalid Unicode escape"))?;
                        self.pos += digits;
                        char::from_u32(code).ok_or_else(|| self.error("invalid Unicode scalar"))?
                    }
                    _ => return Err(self.error("unknown string escape")),
                });
            } else {
                let ch = self.text[self.pos..]
                    .chars()
                    .next()
                    .ok_or_else(|| self.error("invalid string"))?;
                result.push(ch);
                self.pos += ch.len_utf8();
            }
            if result.len() > MAX_STRING {
                return Err(self.error("string exceeds 16 KiB"));
            }
        }
    }
    fn array(&mut self, depth: usize) -> Result<Value, String> {
        self.pos += 1;
        let mut result = Vec::new();
        loop {
            self.space_lines()?;
            if self.byte() == Some(b']') {
                self.pos += 1;
                return Ok(Value::Array(result));
            }
            result.push(self.value(depth)?);
            self.space_lines()?;
            match self.byte() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Value::Array(result));
                }
                _ => return Err(self.error("expected comma or ] in array")),
            }
        }
    }
    fn table(&mut self, depth: usize) -> Result<Value, String> {
        self.pos += 1;
        let mut result = Table::new();
        self.white();
        if self.byte() == Some(b'}') {
            self.pos += 1;
            return Ok(Value::Table(result));
        }
        loop {
            let line = self.line;
            let key = self.key()?;
            self.white();
            self.consume(b'=', "expected = in inline table")?;
            self.white();
            let value = self.value(depth)?;
            if self.line != line {
                return Err(self.error("inline table must fit on one line"));
            }
            if result.insert(key.clone(), value).is_some() {
                return Err(self.error(&format!("duplicate key {key}")));
            }
            self.white();
            match self.byte() {
                Some(b',') => {
                    self.pos += 1;
                    self.white();
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Value::Table(result));
                }
                _ => return Err(self.error("expected comma or } in inline table")),
            }
        }
    }
}
pub(crate) fn canonical(root: &Table) -> String {
    let mut out = String::new();
    for (key, value) in root {
        if is_rows(value) {
            continue;
        }
        out.push_str(key);
        out.push_str(" = ");
        write_value(&mut out, value);
        out.push('\n');
    }
    for (key, value) in root {
        if !is_rows(value) {
            continue;
        }
        if let Value::Array(rows) = value {
            for row in rows {
                if let Value::Table(fields) = row {
                    out.push_str("\n[[");
                    out.push_str(key);
                    out.push_str("]]\n");
                    for (name, item) in fields {
                        out.push_str(name);
                        out.push_str(" = ");
                        write_value(&mut out, item);
                        out.push('\n');
                    }
                }
            }
        }
    }
    out
}
fn is_rows(value: &Value) -> bool {
    matches!(value, Value::Array(rows) if !rows.is_empty() && rows.iter().all(|v| matches!(v, Value::Table(_))))
}
fn write_value(out: &mut String, value: &Value) {
    match value {
        Value::Str(text) => {
            out.push('"');
            for ch in text.chars() {
                match ch {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    '\t' => out.push_str("\\t"),
                    ch if ch.is_control() => out.push_str(&format!("\\u{:04x}", u32::from(ch))),
                    ch => out.push(ch),
                }
            }
            out.push('"');
        }
        Value::Int(value) => out.push_str(&value.to_string()),
        Value::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
        Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                write_value(out, item);
            }
            out.push(']');
        }
        Value::Table(fields) => {
            out.push_str("{ ");
            for (index, (key, item)) in fields.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                out.push_str(key);
                out.push_str(" = ");
                write_value(out, item);
            }
            out.push_str(" }");
        }
    }
}
