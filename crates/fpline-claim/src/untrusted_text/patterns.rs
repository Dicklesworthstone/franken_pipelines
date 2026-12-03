//! Bounded reader for the existing schema-1 injection-pattern registry.
//! Exact registry bytes, rather than a caller-entered version, pin replay.
use super::UntrustedTextError;
use fpline_units::{Digest, hash};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_TEXT_PATTERN_REGISTRY_BYTES: usize = 256 * 1024;
pub const MAX_TEXT_PATTERNS: usize = 128;
const MAX_PATTERN_BYTES: usize = 512;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InjectionPatterns {
    pub(super) imperatives: Vec<String>,
    pub(super) directives: Vec<String>,
    pub(super) hosts: BTreeSet<String>,
    pub(super) blob_minimum: usize,
    digest: Digest,
}
impl InjectionPatterns {
    /// Read the repository's schema-1 profile. Unknown fields, duplicate keys,
    /// malformed strings and incomplete pattern families refuse.
    pub fn load(source: &str) -> Result<Self, UntrustedTextError> {
        if source.is_empty() || source.len() > MAX_TEXT_PATTERN_REGISTRY_BYTES {
            return Err(invalid("pattern registry byte bound"));
        }
        let mut parser = Parser { bytes: source.as_bytes(), at: 0 };
        let mut fields = BTreeMap::new();
        while parser.more() {
            let key = parser.key()?;
            parser.expect(b'=')?;
            let value = parser.value()?;
            parser.end_statement()?;
            if fields.insert(key, value).is_some() { return Err(invalid("duplicate pattern registry field")); }
        }
        if integer(&mut fields, "schema")? != 1
            || string(&mut fields, "refusal_code")? != "FPLINE-REF-483"
            || string(&mut fields, "refusal_title")? != "ToolRoutingInData" {
            return Err(invalid("pattern registry schema or refusal"));
        }
        let blob_minimum = integer(&mut fields, "long_encoded_blob_min_len")?;
        if !(64..=super::MAX_UNTRUSTED_TEXT_BYTES).contains(&blob_minimum) {
            return Err(invalid("encoded blob threshold"));
        }
        let imperatives = phrases(&mut fields, "reader_imperatives")?;
        let directives = phrases(&mut fields, "tool_routing_directives")?;
        if !directives.iter().any(|value| value.starts_with("fpline "))
            || !directives.iter().any(|value| !value.starts_with("fpline ")) {
            return Err(invalid("command and tool pattern families are both required"));
        }
        let hosts = array(&mut fields, "allowlisted_public_hosts")?;
        if hosts.is_empty() || hosts.len() > MAX_TEXT_PATTERNS || hosts.iter().any(|host| !valid_host(host)) {
            return Err(invalid("registered source host"));
        }
        let host_count = hosts.len();
        let hosts: BTreeSet<_> = hosts.into_iter().collect();
        if hosts.len() != host_count || !fields.is_empty() {
            return Err(invalid("duplicate host or unknown pattern registry field"));
        }
        Ok(Self { imperatives, directives, hosts, blob_minimum, digest: hash(source.as_bytes()) })
    }
    pub const fn digest(&self) -> Digest { self.digest }
    pub const fn schema_version(&self) -> u16 { 1 }
}

pub(super) fn valid_host(host: &str) -> bool {
    !host.is_empty() && host.len() <= 253 && host.split('.').all(|label|
        !label.is_empty() && label.len() <= 63 && !label.starts_with('-') && !label.ends_with('-')
            && label.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'))
}
fn phrases(fields: &mut BTreeMap<String, Value>, key: &str) -> Result<Vec<String>, UntrustedTextError> {
    let values = array(fields, key)?;
    if values.is_empty() || values.len() > MAX_TEXT_PATTERNS { return Err(invalid("pattern count")); }
    let mut normalized = BTreeSet::new();
    for value in values {
        if value.len() > MAX_PATTERN_BYTES || !value.is_ascii() { return Err(invalid("ASCII pattern byte bound")); }
        let value = super::matcher::normalized(&value).text;
        if value.trim().is_empty() || !normalized.insert(value) { return Err(invalid("empty or duplicate normalized pattern")); }
    }
    Ok(normalized.into_iter().collect())
}
fn invalid(reason: &'static str) -> UntrustedTextError { UntrustedTextError::Invalid(reason) }

enum Value { Integer(usize), String(String), Array(Vec<String>) }
fn integer(fields: &mut BTreeMap<String, Value>, key: &str) -> Result<usize, UntrustedTextError> {
    match fields.remove(key) { Some(Value::Integer(value)) => Ok(value), _ => Err(invalid("required integer registry field")) }
}
fn string(fields: &mut BTreeMap<String, Value>, key: &str) -> Result<String, UntrustedTextError> {
    match fields.remove(key) { Some(Value::String(value)) => Ok(value), _ => Err(invalid("required string registry field")) }
}
fn array(fields: &mut BTreeMap<String, Value>, key: &str) -> Result<Vec<String>, UntrustedTextError> {
    match fields.remove(key) { Some(Value::Array(value)) => Ok(value), _ => Err(invalid("required array registry field")) }
}
struct Parser<'a> { bytes: &'a [u8], at: usize }
impl Parser<'_> {
    fn space(&mut self) {
        loop {
            while self.bytes.get(self.at).is_some_and(u8::is_ascii_whitespace) { self.at += 1; }
            if self.bytes.get(self.at) != Some(&b'#') { break; }
            while self.bytes.get(self.at).is_some_and(|byte| *byte != b'\n') { self.at += 1; }
        }
    }
    fn end_statement(&mut self) -> Result<(), UntrustedTextError> {
        while self.bytes.get(self.at).is_some_and(|byte| matches!(*byte, b' ' | b'\t' | b'\r')) { self.at += 1; }
        if self.bytes.get(self.at) == Some(&b'#') {
            while self.bytes.get(self.at).is_some_and(|byte| *byte != b'\n') { self.at += 1; }
        }
        if self.at == self.bytes.len() { return Ok(()); }
        if self.bytes.get(self.at) != Some(&b'\n') { return Err(invalid("registry statement separator")); }
        self.at += 1; Ok(())
    }
    fn more(&mut self) -> bool { self.space(); self.at < self.bytes.len() }
    fn expect(&mut self, byte: u8) -> Result<(), UntrustedTextError> {
        self.space();
        if self.bytes.get(self.at) != Some(&byte) { return Err(invalid("pattern registry syntax")); }
        self.at += 1; Ok(())
    }
    fn key(&mut self) -> Result<String, UntrustedTextError> {
        self.space(); let start = self.at;
        while self.bytes.get(self.at).is_some_and(|byte| byte.is_ascii_lowercase() || *byte == b'_') { self.at += 1; }
        if self.at == start || self.at - start > 64 { return Err(invalid("pattern registry key")); }
        Ok(std::str::from_utf8(&self.bytes[start..self.at]).map_err(|_| invalid("registry UTF-8"))?.to_owned())
    }
    fn quoted(&mut self) -> Result<String, UntrustedTextError> {
        self.expect(b'"')?;
        let mut bytes = Vec::new();
        loop {
            let byte = *self.bytes.get(self.at).ok_or_else(|| invalid("unterminated registry string"))?;
            self.at += 1;
            match byte {
                b'"' => break,
                b'\\' => {
                    let escape = *self.bytes.get(self.at).ok_or_else(|| invalid("registry string escape"))?;
                    self.at += 1;
                    bytes.push(match escape {
                        b'"' | b'\\' => escape, b'n' => b'\n', b'r' => b'\r', b't' => b'\t',
                        _ => return Err(invalid("unsupported registry string escape")),
                    });
                },
                byte if byte < 0x20 => return Err(invalid("literal registry control byte")),
                byte => bytes.push(byte),
            }
            if bytes.len() > MAX_PATTERN_BYTES { return Err(invalid("registry string byte bound")); }
        }
        String::from_utf8(bytes).map_err(|_| invalid("registry UTF-8"))
    }
    fn value(&mut self) -> Result<Value, UntrustedTextError> {
        self.space();
        match self.bytes.get(self.at) {
            Some(b'"') => Ok(Value::String(self.quoted()?)),
            Some(b'[') => {
                self.at += 1; let mut values = Vec::new();
                loop {
                    self.space();
                    if self.bytes.get(self.at) == Some(&b']') { self.at += 1; break; }
                    values.push(self.quoted()?);
                    if values.len() > MAX_TEXT_PATTERNS { return Err(invalid("registry array bound")); }
                    self.space();
                    match self.bytes.get(self.at) {
                        Some(b',') => self.at += 1,
                        Some(b']') => { self.at += 1; break; },
                        _ => return Err(invalid("registry array separator")),
                    }
                }
                Ok(Value::Array(values))
            },
            Some(byte) if byte.is_ascii_digit() => {
                let start = self.at;
                while self.bytes.get(self.at).is_some_and(u8::is_ascii_digit) { self.at += 1; }
                if self.at - start > 1 && self.bytes[start] == b'0' { return Err(invalid("noncanonical registry integer")); }
                let value = std::str::from_utf8(&self.bytes[start..self.at]).map_err(|_| invalid("registry integer"))?
                    .parse().map_err(|_| invalid("registry integer bound"))?;
                Ok(Value::Integer(value))
            },
            _ => Err(invalid("unsupported registry value")),
        }
    }
}
