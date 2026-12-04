#![forbid(unsafe_code)]

//! Shared std-only RFC 8259 JSON parser and canonical emitter for all `xtask`
//! subcommands (`fpl-nbol`, §42.3 budget discipline).

use std::collections::BTreeMap;
use std::fmt::Write as _;

const MAX_DEPTH: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(String),
    Str(String),
    Array(Vec<Json>),
    Object(BTreeMap<String, Json>),
}

impl Json {
    pub fn as_object(&self) -> Option<&BTreeMap<String, Json>> {
        match self {
            Self::Object(m) => Some(m),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Self::Array(a) => Some(a.as_slice()),
            _ => None,
        }
    }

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
            Self::Number(s) => s.parse::<i64>().ok(),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Number(s) => s.parse::<f64>().ok().filter(|n| n.is_finite()),
            _ => None,
        }
    }

    pub fn as_usize(&self) -> Option<usize> {
        let Self::Number(raw) = self else { return None };
        if let Ok(integer) = raw.parse() {
            return Some(integer);
        }

        // Keep the exact decimal coefficient. A float round-trip can turn a
        // fraction into an integer or saturate an overflowing count on cast.
        let (mantissa, exponent) = match raw.split_once(['e', 'E']) {
            Some((mantissa, exponent)) => (mantissa, exponent.parse::<i64>().ok()?),
            None => (raw.as_str(), 0),
        };
        let negative = mantissa.starts_with('-');
        let mantissa = mantissa.strip_prefix('-').unwrap_or(mantissa);
        let (whole, fractional) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let digits = whole.bytes().chain(fractional.bytes());
        if whole.is_empty() || !digits.clone().all(|digit| digit.is_ascii_digit()) {
            return None;
        }
        if digits.clone().all(|digit| digit == b'0') {
            return Some(0);
        }
        if negative {
            return None;
        }

        let shift = i128::from(exponent) - fractional.len() as i128;
        let digit_count = whole.len() + fractional.len();
        let retained = if shift < 0 {
            digit_count.checked_sub(usize::try_from(-shift).ok()?)?
        } else {
            digit_count
        };
        if !digits.clone().skip(retained).all(|digit| digit == b'0') {
            return None;
        }
        let coefficient = digits.take(retained).try_fold(0usize, |value, digit| {
            value.checked_mul(10)?.checked_add(usize::from(digit - b'0'))
        })?;
        coefficient.checked_mul(10usize.checked_pow(u32::try_from(shift.max(0)).ok()?)?)
    }

    pub fn get(&self, key: &str) -> Option<&Json> {
        self.as_object().and_then(|m| m.get(key))
    }

    /// Canonical compact JSON encoding (keys sorted via `BTreeMap`, no extra whitespace).
    pub fn to_canonical_json(&self) -> String {
        let mut out = String::new();
        self.write_canonical(&mut out);
        out
    }

    fn write_canonical(&self, out: &mut String) {
        match self {
            Self::Null => out.push_str("null"),
            Self::Bool(true) => out.push_str("true"),
            Self::Bool(false) => out.push_str("false"),
            Self::Number(n) => out.push_str(n),
            Self::Str(s) => write_string(s, out),
            Self::Array(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    item.write_canonical(out);
                }
                out.push(']');
            }
            Self::Object(map) => {
                out.push('{');
                for (i, (k, v)) in map.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_string(k, out);
                    out.push(':');
                    v.write_canonical(out);
                }
                out.push('}');
            }
        }
    }
}

pub fn write_string(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

pub fn escape_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    write_string(s, &mut out);
    out
}

pub fn opt_str(v: Option<&str>) -> String {
    v.map_or_else(|| "null".to_owned(), escape_str)
}

pub fn opt_u64(v: Option<u64>) -> String {
    v.map_or_else(|| "null".to_owned(), |n| n.to_string())
}

pub fn opt_u16(v: Option<u16>) -> String {
    v.map_or_else(|| "null".to_owned(), |n| n.to_string())
}

pub fn str_array(items: &[String]) -> String {
    let parts: Vec<String> = items.iter().map(|s| escape_str(s)).collect();
    format!("[{}]", parts.join(","))
}

pub fn parse(src: &str) -> Result<Json, String> {
    let mut p = Parser { source: src, pos: 0 };
    let val = p.parse_value(0)?;
    p.skip_ws();
    if p.pos != src.len() {
        return Err(format!("trailing bytes in JSON at byte {}", p.pos));
    }
    Ok(val)
}

struct Parser<'a> {
    source: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u8> {
        self.source.as_bytes().get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    fn parse_value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > MAX_DEPTH {
            return Err("JSON nesting depth exceeded".to_owned());
        }
        self.skip_ws();
        let b = self.peek().ok_or_else(|| format!("unexpected EOF at byte {}", self.pos))?;
        match b {
            b'n' => self.parse_lit(b"null", Json::Null),
            b't' => self.parse_lit(b"true", Json::Bool(true)),
            b'f' => self.parse_lit(b"false", Json::Bool(false)),
            b'"' => self.parse_string().map(Json::Str),
            b'[' => self.parse_array(depth + 1),
            b'{' => self.parse_object(depth + 1),
            b'-' | b'0'..=b'9' => self.parse_number(),
            other => Err(format!("unexpected byte '{}' at byte {}", other as char, self.pos)),
        }
    }

    fn parse_lit(&mut self, lit: &[u8], val: Json) -> Result<Json, String> {
        if self.source.as_bytes()[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Ok(val)
        } else {
            Err(format!("invalid literal at byte {}", self.pos))
        }
    }

    fn parse_hex4(&mut self) -> Result<u16, String> {
        if self.pos + 4 > self.source.len() {
            return Err("truncated \\uXXXX escape".to_owned());
        }
        let s = std::str::from_utf8(&self.source.as_bytes()[self.pos..self.pos + 4])
            .map_err(|e| format!("invalid hex escape: {e}"))?;
        let val = u16::from_str_radix(s, 16).map_err(|_| format!("invalid hex escape '\\u{s}'"))?;
        self.pos += 4;
        Ok(val)
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return Err(format!("expected '\"' at byte {}", self.pos));
        }
        self.pos += 1;
        let mut out = String::new();
        while let Some(b) = self.peek() {
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = self.peek().ok_or_else(|| "unterminated escape in JSON string".to_owned())?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{08}'),
                    b'f' => out.push('\u{0C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        let cp = if (0xD800..=0xDBFF).contains(&code) {
                            if !self.source.as_bytes()[self.pos..].starts_with(b"\\u") {
                                return Err("unpaired high surrogate in JSON string".to_owned());
                            }
                            self.pos += 2;
                            let low = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err("invalid low surrogate in JSON string".to_owned());
                            }
                            0x10000 + (((u32::from(code) - 0xD800) << 10) | (u32::from(low) - 0xDC00))
                        } else {
                            u32::from(code)
                        };
                        let ch = char::from_u32(cp)
                            .ok_or_else(|| "invalid unicode scalar in JSON".to_owned())?;
                        out.push(ch);
                    }
                    other => return Err(format!("invalid JSON escape \\{} at byte {}", other as char, self.pos)),
                }
            } else {
                // `source` is already UTF-8. Successful escapes consume ASCII bytes,
                // and raw characters advance by their full UTF-8 width.
                let ch = self.source.get(self.pos..).and_then(|rest| rest.chars().next())
                    .ok_or_else(|| "unexpected EOF in JSON string".to_owned())?;
                if (ch as u32) < 0x20 {
                    return Err(format!("unescaped control char at byte {}", self.pos));
                }
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        Err("unterminated JSON string".to_owned())
    }

    fn parse_number(&mut self) -> Result<Json, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                self.pos += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err(format!("invalid JSON number at byte {start}")),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(format!("invalid fractional JSON number at byte {start}"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(format!("invalid exponent in JSON number at byte {start}"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let s = std::str::from_utf8(&self.source.as_bytes()[start..self.pos])
            .map_err(|e| format!("UTF-8 error in number: {e}"))?;
        Ok(Json::Number(s.to_owned()))
    }

    fn parse_array(&mut self, depth: usize) -> Result<Json, String> {
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Array(items));
        }
        loop {
            items.push(self.parse_value(depth)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Array(items));
                }
                _ => return Err(format!("expected ',' or ']' at byte {}", self.pos)),
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<Json, String> {
        self.pos += 1;
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Object(map));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(format!("expected ':' at byte {}", self.pos));
            }
            self.pos += 1;
            let val = self.parse_value(depth)?;
            if map.insert(key.clone(), val).is_some() {
                return Err(format!("duplicate JSON object key {key:?}"));
            }
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Object(map));
                }
                _ => return Err(format!("expected ',' or '}}' at byte {}", self.pos)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_parse_and_canonical_roundtrip() {
        let src = r#"{"z": [1, 2.5, -3e1, true, false, null], "a": "hi\n\"\\\uD83D\uDE00"}"#;
        let doc = parse(src).expect("valid JSON");
        assert_eq!(doc.get("a").and_then(Json::as_str), Some("hi\n\"\\😀"));
        let arr = doc.get("z").and_then(Json::as_array).expect("array");
        assert_eq!(arr[0].as_i64(), Some(1));
        assert_eq!(arr[0].as_usize(), Some(1));
        assert_eq!(arr[1].as_f64(), Some(2.5));
        assert_eq!(arr[2].as_f64(), Some(-30.0));
        assert_eq!(arr[3].as_bool(), Some(true));
        let canon = doc.to_canonical_json();
        assert_eq!(parse(&canon).expect("reparse canonical"), doc);
        assert_eq!(opt_str(None), "null");
        assert_eq!(opt_str(Some("x")), "\"x\"");
        assert_eq!(opt_u64(Some(42)), "42");
        assert_eq!(opt_u16(None), "null");
        assert_eq!(str_array(&["a".to_owned(), "b".to_owned()]), "[\"a\",\"b\"]");
    }

    #[test]
    fn json_rejects_trailing_and_invalid_surrogate() {
        assert!(parse("{} []").is_err());
        assert!(parse("\"\\uD800\"").is_err());
        assert!(parse("[1,]").is_err());
    }

    #[test]
    fn object_keys_must_be_unique_after_decoding() {
        for duplicate in [r#"{"key":1,"key":2}"#, r#"{"key":1,"k\u0065y":2}"#] {
            assert!(parse(duplicate).unwrap_err().contains("duplicate JSON object key"));
        }
        assert!(parse(r#"{"key":1,"nested":{"key":2}}"#).is_ok());
    }

    #[test]
    fn unsigned_counts_are_exact_and_range_checked() {
        fn count(number: &str) -> Option<usize> {
            parse(number).unwrap().as_usize()
        }
        for (number, expected) in [("10.0", 10), ("1.20e2", 120), ("200e-2", 2), ("-0.0", 0)] {
            assert_eq!(count(number), Some(expected), "{number}");
        }
        assert_eq!(count(&format!("{}.0", usize::MAX)), Some(usize::MAX));
        for number in ["9.999999999999999999", "1e-400", "-1.0", "21e-1", "1e100", "1e-9223372036854775808"] {
            assert_eq!(count(number), None, "{number}");
        }
        assert_eq!(count(&(usize::MAX as u128 + 1).to_string()), None);
    }
}
