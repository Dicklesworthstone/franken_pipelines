//! Bounded JSON with exact number tokens and deterministic object ordering.
//! No parsed number crosses a floating-point representation.
use crate::EnvelopeError;
use std::collections::BTreeMap;

pub const MAX_BYTES: usize = 1024 * 1024;
pub const MAX_DEPTH: usize = 32;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<Value>),
    Object(BTreeMap<String, Value>),
}
impl Value {
    pub fn string(value: impl Into<String>) -> Self { Self::String(value.into()) }
    pub fn unsigned(value: u64) -> Self { Self::Number(value.to_string()) }
    pub fn get(&self, key: &str) -> Option<&Self> {
        match self { Self::Object(map) => map.get(key), _ => None }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self { Self::String(value) => Some(value), _ => None }
    }
}
pub fn parse(bytes: &[u8]) -> Result<Value, EnvelopeError> {
    if bytes.len() > MAX_BYTES { return Err(EnvelopeError::Limit); }
    let input = std::str::from_utf8(bytes)
        .map_err(|_| EnvelopeError::Json("non-UTF-8 input".into()))?;
    let mut parser = Parser { input, pos: 0 };
    let value = parser.value(0)?;
    parser.space();
    if parser.pos != input.len() { return Err(parser.error("trailing bytes")); }
    Ok(value)
}
pub fn encode(value: &Value) -> Result<Vec<u8>, EnvelopeError> {
    let mut writer = Writer(Vec::new());
    writer.value(value, 0)?;
    Ok(writer.0)
}
/// Encode an existing object by reference, checking bounds before any clone of
/// caller-constructed nested values. Owners use this at construction boundaries.
pub fn encode_object(map: &BTreeMap<String, Value>) -> Result<Vec<u8>, EnvelopeError> {
    let mut writer = Writer(Vec::new());
    writer.object(map, 0)?;
    Ok(writer.0)
}
struct Parser<'a> { input: &'a str, pos: usize }
impl Parser<'_> {
    fn error(&self, message: &str) -> EnvelopeError {
        EnvelopeError::Json(format!("{message} at byte {}", self.pos))
    }
    fn space(&mut self) {
        while self.input.as_bytes().get(self.pos).is_some_and(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }
    fn byte(&mut self, expected: u8) -> Result<(), EnvelopeError> {
        if self.input.as_bytes().get(self.pos) != Some(&expected) {
            return Err(self.error("unexpected token"));
        }
        self.pos += 1;
        Ok(())
    }
    fn value(&mut self, depth: usize) -> Result<Value, EnvelopeError> {
        if depth > MAX_DEPTH { return Err(EnvelopeError::Limit); }
        self.space();
        match self.input.as_bytes().get(self.pos).copied() {
            Some(b'"') => self.string().map(Value::String),
            Some(b'{') => {
                self.pos += 1;
                self.space();
                let mut map = BTreeMap::new();
                if self.input.as_bytes().get(self.pos) == Some(&b'}') {
                    self.pos += 1;
                    return Ok(Value::Object(map));
                }
                loop {
                    self.space();
                    let key = self.string()?;
                    self.space();
                    self.byte(b':')?;
                    let value = self.value(depth + 1)?;
                    if map.insert(key, value).is_some() {
                        return Err(self.error("duplicate object key"));
                    }
                    self.space();
                    if self.input.as_bytes().get(self.pos) == Some(&b'}') {
                        self.pos += 1;
                        return Ok(Value::Object(map));
                    }
                    self.byte(b',')?;
                }
            }
            Some(b'[') => {
                self.pos += 1;
                self.space();
                let mut items = Vec::new();
                if self.input.as_bytes().get(self.pos) == Some(&b']') {
                    self.pos += 1;
                    return Ok(Value::Array(items));
                }
                loop {
                    items.push(self.value(depth + 1)?);
                    self.space();
                    if self.input.as_bytes().get(self.pos) == Some(&b']') {
                        self.pos += 1;
                        return Ok(Value::Array(items));
                    }
                    self.byte(b',')?;
                }
            }
            Some(b't') => { self.literal("true")?; Ok(Value::Bool(true)) }
            Some(b'f') => { self.literal("false")?; Ok(Value::Bool(false)) }
            Some(b'n') => { self.literal("null")?; Ok(Value::Null) }
            Some(b'-' | b'0'..=b'9') => {
                let start = self.pos;
                self.pos = number_end(self.input.as_bytes(), start)
                    .ok_or_else(|| self.error("invalid number"))?;
                Ok(Value::Number(self.input[start..self.pos].into()))
            }
            _ => Err(self.error("expected JSON value")),
        }
    }
    fn literal(&mut self, token: &str) -> Result<(), EnvelopeError> {
        if !self.input[self.pos..].starts_with(token) {
            return Err(self.error("invalid literal"));
        }
        self.pos += token.len();
        Ok(())
    }
    fn hex4(&mut self) -> Result<u16, EnvelopeError> {
        let end = self.pos.checked_add(4).ok_or(EnvelopeError::Limit)?;
        let bytes = self.input.as_bytes().get(self.pos..end)
            .ok_or_else(|| self.error("truncated unicode escape"))?;
        let mut value = 0_u16;
        for byte in bytes {
            let n = match byte {
                b'0'..=b'9' => byte - b'0',
                b'a'..=b'f' => byte - b'a' + 10,
                b'A'..=b'F' => byte - b'A' + 10,
                _ => return Err(self.error("invalid unicode escape")),
            };
            value = (value << 4) | u16::from(n);
        }
        self.pos = end;
        Ok(value)
    }
    fn string(&mut self) -> Result<String, EnvelopeError> {
        self.byte(b'"')?;
        let mut output = String::new();
        loop {
            let ch = self.input[self.pos..].chars().next()
                .ok_or_else(|| self.error("unterminated string"))?;
            self.pos += ch.len_utf8();
            match ch {
                '"' => return Ok(output),
                '\\' => {
                    let esc = *self.input.as_bytes().get(self.pos)
                        .ok_or_else(|| self.error("truncated escape"))?;
                    self.pos += 1;
                    match esc {
                        b'"' => output.push('"'), b'\\' => output.push('\\'),
                        b'/' => output.push('/'), b'b' => output.push('\x08'),
                        b'f' => output.push('\x0c'), b'n' => output.push('\n'),
                        b'r' => output.push('\r'), b't' => output.push('\t'),
                        b'u' => {
                            let high = self.hex4()?;
                            let code = if (0xd800..=0xdbff).contains(&high) {
                                self.byte(b'\\')?; self.byte(b'u')?;
                                let low = self.hex4()?;
                                if !(0xdc00..=0xdfff).contains(&low) {
                                    return Err(self.error("invalid low surrogate"));
                                }
                                0x10000 + ((u32::from(high) - 0xd800) << 10)
                                    + (u32::from(low) - 0xdc00)
                            } else { u32::from(high) };
                            output.push(char::from_u32(code)
                                .ok_or_else(|| self.error("unpaired surrogate"))?);
                        }
                        _ => return Err(self.error("invalid string escape")),
                    }
                }
                ch if ch < '\u{20}' => return Err(self.error("unescaped control character")),
                ch => output.push(ch),
            }
        }
    }
}
fn number_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut p = start;
    if bytes.get(p) == Some(&b'-') { p += 1; }
    match bytes.get(p)? {
        b'0' => p += 1,
        b'1'..=b'9' => {
            p += 1;
            while bytes.get(p).is_some_and(u8::is_ascii_digit) { p += 1; }
        }
        _ => return None,
    }
    if bytes.get(p) == Some(&b'.') {
        p += 1;
        let first = p;
        while bytes.get(p).is_some_and(u8::is_ascii_digit) { p += 1; }
        if first == p { return None; }
    }
    if matches!(bytes.get(p), Some(b'e' | b'E')) {
        p += 1;
        if matches!(bytes.get(p), Some(b'+' | b'-')) { p += 1; }
        let first = p;
        while bytes.get(p).is_some_and(u8::is_ascii_digit) { p += 1; }
        if first == p { return None; }
    }
    Some(p)
}
struct Writer(Vec<u8>);
impl Writer {
    fn add(&mut self, bytes: &[u8]) -> Result<(), EnvelopeError> {
        if bytes.len() > MAX_BYTES.saturating_sub(self.0.len()) {
            return Err(EnvelopeError::Limit);
        }
        self.0.extend_from_slice(bytes);
        Ok(())
    }
    fn string(&mut self, text: &str) -> Result<(), EnvelopeError> {
        self.add(b"\"")?;
        for ch in text.chars() {
            match ch {
                '"' => self.add(b"\\\"")?, '\\' => self.add(b"\\\\")?,
                '\n' => self.add(b"\\n")?, '\r' => self.add(b"\\r")?,
                '\t' => self.add(b"\\t")?, '\x08' => self.add(b"\\b")?,
                '\x0c' => self.add(b"\\f")?,
                ch if ch < '\u{20}' => self.add(format!("\\u{:04x}", u32::from(ch)).as_bytes())?,
                ch => self.add(ch.encode_utf8(&mut [0; 4]).as_bytes())?,
            }
        }
        self.add(b"\"")
    }
    fn value(&mut self, value: &Value, depth: usize) -> Result<(), EnvelopeError> {
        if depth > MAX_DEPTH { return Err(EnvelopeError::Limit); }
        match value {
            Value::Null => self.add(b"null"),
            Value::Bool(value) => self.add(if *value { b"true" } else { b"false" }),
            Value::String(value) => self.string(value),
            Value::Number(value) => {
                if number_end(value.as_bytes(), 0) != Some(value.len()) {
                    return Err(EnvelopeError::Json("invalid number token".into()));
                }
                self.add(value.as_bytes())
            }
            Value::Array(values) => {
                self.add(b"[")?;
                for (i, value) in values.iter().enumerate() {
                    if i != 0 { self.add(b",")?; }
                    self.value(value, depth + 1)?;
                }
                self.add(b"]")
            }
            Value::Object(map) => self.object(map, depth),
        }
    }
    fn object(&mut self, map: &BTreeMap<String, Value>, depth: usize)
        -> Result<(), EnvelopeError>
    {
        if depth > MAX_DEPTH { return Err(EnvelopeError::Limit); }
        self.add(b"{")?;
        for (i, (key, value)) in map.iter().enumerate() {
            if i != 0 { self.add(b",")?; }
            self.string(key)?; self.add(b":")?;
            self.value(value, depth + 1)?;
        }
        self.add(b"}")
    }
}
