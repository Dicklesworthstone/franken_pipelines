//! FMT-TESTLOG-1 neutral canonical NDJSON codec.
//!
//! This layer checks version, wire shape, canonical ordering, UTF-8/NFC, exact
//! number spelling and resource bounds. It deliberately does not certify a test
//! result: registry lookups, run bracketing, comparisons, digest bindings, secret
//! scans and evidence admission are owned by BD-042 and its callers.

use crate::{CodecError, frame::VersionPolicy, unicode};
use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use std::collections::{BTreeMap, BTreeSet};

pub const SCHEMA: &str = "fpline.testlog/1";
pub const UNICODE_VERSION: &str = unicode::VERSION;
pub const MAX_RECORD_BYTES: usize = 1024 * 1024;
pub const MAX_LOG_BYTES: usize = 32 * MAX_RECORD_BYTES;
pub const MAX_DEPTH: usize = 32;
pub const KEYS: [&str; 24] = [
    "schema",
    "ts",
    "run_id",
    "seq",
    "bead",
    "gate",
    "stage",
    "step",
    "seed",
    "inputs",
    "inputs_digest",
    "expected",
    "observed",
    "cmp",
    "tolerance_id",
    "verdict",
    "decision",
    "reason",
    "refusal",
    "fault",
    "exec",
    "vt_ns",
    "elapsed_ms",
    "crash_pack",
];

/// Validate the UTC calendar date and the fixed millisecond spelling of `ts`.
pub fn is_valid_ts(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 24
        || b[4] != b'-' || b[7] != b'-' || b[10] != b'T'
        || b[13] != b':' || b[16] != b':' || b[19] != b'.' || b[23] != b'Z'
    {
        return false;
    }
    let dig = |r: std::ops::Range<usize>| {
        let slice = &b[r];
        if slice.iter().all(u8::is_ascii_digit) {
            std::str::from_utf8(slice).ok()?.parse::<u32>().ok()
        } else {
            None
        }
    };
    let (Some(y), Some(m), Some(d), Some(hh), Some(mm), Some(ss), Some(_ms)) = (
        dig(0..4), dig(5..7), dig(8..10), dig(11..13), dig(14..16), dig(17..19), dig(20..23),
    ) else {
        return false;
    };
    let leap = (y.is_multiple_of(4) && !y.is_multiple_of(100)) || y.is_multiple_of(400);
    let max_d = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    y != 0 && (1..=max_d).contains(&d) && hh <= 23 && mm <= 59 && ss <= 59
}

/// Validate the bounded ASCII run identifier shared by all records of one run.
pub fn is_valid_run_id(s: &str) -> bool {
    (8..=128).contains(&s.len())
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'-'))
}

/// Validate a canonical unsigned decimal string, including the u64 bound.
pub fn is_valid_u64_str(s: &str) -> bool {
    parse_unsigned(s).is_some()
}

fn parse_unsigned(s: &str) -> Option<u64> {
    if (s.len() > 1 && s.starts_with('0')) || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// Neutral JSON values. Numbers retain their lexical decimal representation;
/// no codec operation converts quantity mantissas or integers through f64.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}

impl ClassifiedOutput for Value {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

impl Value {
    pub fn string(value: impl Into<String>) -> Self {
        Self::String(value.into())
    }

    pub fn unsigned(value: u64) -> Self {
        Self::Number(value.to_string())
    }

    pub fn get(&self, name: &str) -> Option<&Self> {
        if let Self::Object(entries) = self {
            entries
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value)
        } else {
            None
        }
    }

    fn get_mut(&mut self, name: &str) -> Option<&mut Self> {
        if let Self::Object(entries) = self {
            entries
                .iter_mut()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value)
        } else {
            None
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        if let Self::String(value) = self {
            Some(value)
        } else {
            None
        }
    }
}

/// A structurally valid v1 record. This is not an evidence-admission receipt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    value: Value,
}

impl ClassifiedOutput for Record {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

impl Record {
    /// Construct a record in the schema's canonical order. Unknown/missing keys
    /// refuse. Set-valued inputs and typed maps are sorted by key.
    pub fn from_fields(fields: BTreeMap<String, Value>) -> Result<Self, CodecError> {
        Self::from_value(Value::Object(fields.into_iter().collect()))
    }

    pub fn from_value(mut value: Value) -> Result<Self, CodecError> {
        // Bound recursive user-constructed values before walking the schema.
        let _ = json_bytes(&value)?;
        shape(&mut value, &KEYS)?;
        let schema = text(field(&value, "schema"), "schema")?;
        let version = schema
            .strip_prefix("fpline.testlog/")
            .filter(|version| !version.is_empty() && !version.starts_with('0'))
            .and_then(|version| version.parse::<u16>().ok())
            .ok_or(CodecError::InvalidField("schema"))?;
        VersionPolicy::initial().check(version)?;
        if schema != SCHEMA {
            return Err(CodecError::NonCanonical("schema"));
        }
        for name in [
            "ts",
            "run_id",
            "bead",
            "step",
            "inputs_digest",
            "cmp",
            "verdict",
            "decision",
        ] {
            text(field(&value, name), name)?;
        }
        if !is_valid_ts(text(field(&value, "ts"), "ts")?) {
            return Err(CodecError::InvalidField("ts"));
        }
        unsigned(field(&value, "seq"), "seq")?;
        if !["eq", "tol", "le", "lt", "ge", "gt", "in", "set_eq", "none"]
            .contains(&text(field(&value, "cmp"), "cmp")?)
        {
            return Err(CodecError::InvalidField("cmp"));
        }
        if !["PASS", "FAIL", "NOT-RUN"].contains(&text(field(&value, "verdict"), "verdict")?) {
            return Err(CodecError::InvalidField("verdict"));
        }
        digest(text(field(&value, "inputs_digest"), "inputs_digest")?, true)?;
        for name in [
            "gate",
            "stage",
            "tolerance_id",
            "reason",
            "vt_ns",
            "crash_pack",
        ] {
            optional_text(field(&value, name), name)?;
        }
        elapsed(field(&value, "elapsed_ms"))?;
        seed(field_mut(&mut value, "seed"))?;
        string_map(field_mut(&mut value, "inputs"), "inputs")?;
        if let Value::Object(inputs) = field(&value, "inputs") {
            for (_, value) in inputs {
                digest(text(value, "input digest")?, false)?;
            }
        }
        for (name, expectation) in [("expected", true), ("observed", false)] {
            let typed = field_mut(&mut value, name);
            if *typed != Value::Null {
                typed_value(typed, expectation, 0)?;
            }
        }
        let refusal = field_mut(&mut value, "refusal");
        if *refusal != Value::Null {
            shape(refusal, &["code", "title"])?;
            refusal_code(text(field(refusal, "code"), "refusal.code")?)?;
            text(field(refusal, "title"), "refusal.title")?;
        }
        let fault = field_mut(&mut value, "fault");
        if *fault != Value::Null {
            shape(fault, &["class", "library", "trial", "control"])?;
            for name in ["class", "library", "control"] {
                text(field(fault, name), name)?;
            }
            unsigned(field(fault, "trial"), "fault.trial")?;
        }
        let exec = field_mut(&mut value, "exec");
        if *exec != Value::Null {
            execution(exec)?;
        }
        let record = Self { value };
        record.encode_line()?;
        Ok(record)
    }

    pub fn get(&self, field: &str) -> Option<&Value> {
        self.value.get(field)
    }

    pub fn as_value(&self) -> &Value {
        &self.value
    }

    /// Returns one complete LF-terminated record.
    pub fn encode_line(&self) -> Result<Vec<u8>, CodecError> {
        let mut out = json_bytes(&self.value)?;
        if out.len() >= MAX_RECORD_BYTES {
            return Err(CodecError::LengthLimit {
                declared: out.len() + 1,
                maximum: MAX_RECORD_BYTES,
            });
        }
        out.push(b'\n');
        Ok(out)
    }

    /// Canonical trace projection for an already decoded record. The field
    /// order is the wire order, including in typed values. Only run.start
    /// loses host and runner. A virtual timestamp remains part of the trace.
    pub fn encode_trace_line(&self) -> Result<Vec<u8>, CodecError> {
        let mut projected = self.value.clone();
        if self.get("step").and_then(Value::as_str) == Some("run.start")
            && let Some(Value::Object(entries)) = projected.get_mut("observed").and_then(|v| v.get_mut("v"))
        {
            entries.retain(|(k, _)| !matches!(k.as_str(), "host" | "runner"));
        }
        if let Value::Object(fields) = &mut projected {
            fields.retain(|(k, _)| !matches!(k.as_str(), "ts" | "run_id" | "elapsed_ms" | "crash_pack"));
        }
        let mut out = json_bytes(&projected)?;
        out.push(b'\n');
        Ok(out)
    }

    pub fn decode_line(bytes: &[u8]) -> Result<Self, CodecError> {
        if bytes.len() > MAX_RECORD_BYTES {
            return Err(CodecError::LengthLimit {
                declared: bytes.len(),
                maximum: MAX_RECORD_BYTES,
            });
        }
        let body = bytes
            .strip_suffix(b"\n")
            .ok_or(CodecError::NonCanonical("missing LF terminator"))?;
        let value = parse_json(body)?;
        let record = Self::from_value(value)?;
        if record.encode_line()? != bytes {
            return Err(CodecError::NonCanonical(
                "JSON field order, spelling or whitespace",
            ));
        }
        Ok(record)
    }
}

pub fn decode(bytes: &[u8]) -> Result<Vec<Record>, CodecError> {
    if bytes.len() > MAX_LOG_BYTES {
        return Err(CodecError::LengthLimit {
            declared: bytes.len(),
            maximum: MAX_LOG_BYTES,
        });
    }
    if bytes.is_empty() {
        return Err(CodecError::InvalidField("empty testlog"));
    }
    bytes
        .split_inclusive(|byte| *byte == b'\n')
        .map(Record::decode_line)
        .collect()
}

pub fn encode(records: &[Record]) -> Result<Vec<u8>, CodecError> {
    if records.is_empty() {
        return Err(CodecError::InvalidField("empty testlog"));
    }
    let mut bytes = Vec::new();
    for record in records {
        let line = record.encode_line()?;
        let len = bytes
            .len()
            .checked_add(line.len())
            .ok_or(CodecError::LengthLimit {
                declared: usize::MAX,
                maximum: MAX_LOG_BYTES,
            })?;
        if len > MAX_LOG_BYTES {
            return Err(CodecError::LengthLimit {
                declared: len,
                maximum: MAX_LOG_BYTES,
            });
        }
        bytes.extend_from_slice(&line);
    }
    Ok(bytes)
}

fn field<'a>(value: &'a Value, name: &str) -> &'a Value {
    // Every call follows `shape` with this field in the required key set.
    value.get(name).expect("validated object field")
}

fn field_mut<'a>(value: &'a mut Value, name: &str) -> &'a mut Value {
    value.get_mut(name).expect("validated object field")
}

fn shape(value: &mut Value, keys: &[&'static str]) -> Result<(), CodecError> {
    let Value::Object(entries) = value else {
        return Err(CodecError::InvalidField("object"));
    };
    for key in keys {
        if !entries.iter().any(|(name, _)| name == key) {
            return Err(CodecError::MissingField(key));
        }
    }
    if entries.len() != keys.len() {
        return Err(CodecError::InvalidField("object keys"));
    }
    let mut seen = BTreeSet::new();
    if entries.iter().any(|(key, _)| !seen.insert(key.as_str())) {
        return Err(CodecError::DuplicateKey);
    }
    drop(seen);
    for (index, key) in keys.iter().enumerate() {
        let position = entries
            .iter()
            .position(|(name, _)| name == key)
            .expect("key checked above");
        entries.swap(index, position);
    }
    Ok(())
}

fn text<'a>(value: &'a Value, name: &'static str) -> Result<&'a str, CodecError> {
    value.as_str().ok_or(CodecError::InvalidField(name))
}

fn optional_text(value: &Value, name: &'static str) -> Result<(), CodecError> {
    if *value != Value::Null {
        text(value, name)?;
    }
    Ok(())
}

fn unsigned(value: &Value, name: &'static str) -> Result<u64, CodecError> {
    let Value::Number(number) = value else {
        return Err(CodecError::InvalidField(name));
    };
    parse_unsigned(number).ok_or(CodecError::InvalidField(name))
}

fn elapsed(value: &Value) -> Result<(), CodecError> {
    let Value::Number(number) = value else {
        return Err(CodecError::InvalidField("elapsed_ms"));
    };
    if number.starts_with('-') || number.contains(['e', 'E']) {
        return Err(CodecError::InvalidField("elapsed_ms"));
    }
    if let Some((_, fraction)) = number.split_once('.')
        && (fraction.len() > 3 || (fraction.len() > 1 && fraction.ends_with('0')))
    {
        return Err(CodecError::NonCanonical("elapsed_ms"));
    }
    Ok(())
}

fn string_map(value: &mut Value, name: &'static str) -> Result<(), CodecError> {
    let Value::Object(entries) = value else {
        return Err(CodecError::InvalidField(name));
    };
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    for (_, value) in entries {
        text(value, name)?;
    }
    Ok(())
}

fn seed(value: &mut Value) -> Result<(), CodecError> {
    let kind = text(
        value.get("kind").ok_or(CodecError::MissingField("kind"))?,
        "seed.kind",
    )?
    .to_owned();
    let ranged = value.get("range").is_some();
    shape(
        value,
        if ranged {
            &["kind", "value", "range"]
        } else {
            &["kind", "value"]
        },
    )?;
    match kind.as_str() {
        "none" => {
            if *field(value, "value") != Value::Null || ranged {
                return Err(CodecError::InvalidField("seed.value"));
            }
        }
        "lab" | "generator" => {
            let seed_text = text(field(value, "value"), "seed.value")?;
            unsigned(&Value::Number(seed_text.to_owned()), "seed.value")?;
            if ranged {
                if kind != "generator" {
                    return Err(CodecError::InvalidField("seed.range"));
                }
                let range = field_mut(value, "range");
                shape(range, &["lo", "hi"])?;
                for name in ["lo", "hi"] {
                    let bound = text(field(range, name), "seed.range")?;
                    unsigned(&Value::Number(bound.to_owned()), "seed.range")?;
                }
            }
        }
        "fixture" | "commitment" => {
            let seed = text(field(value, "value"), "seed.value")?;
            if kind == "commitment" {
                let hex = seed.strip_prefix("blake3:").or_else(|| seed.strip_prefix("sha256:")).unwrap_or(seed);
                if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
                    return Err(CodecError::InvalidField("seed.value"));
                }
            }
            if seed.is_empty() || ranged {
                return Err(CodecError::InvalidField("seed.value"));
            }
        }
        _ => return Err(CodecError::InvalidField("seed.kind")),
    }
    Ok(())
}

fn typed_value(value: &mut Value, expectation: bool, depth: usize) -> Result<(), CodecError> {
    if depth > MAX_DEPTH {
        return Err(CodecError::DepthLimit);
    }
    let tag = text(
        value.get("t").ok_or(CodecError::MissingField("t"))?,
        "typed value tag",
    )?
    .to_owned();
    let keys: &[&'static str] = match tag.as_str() {
        "int" | "bool" | "str" | "digest" | "list" | "map" => &["t", "v"],
        "exact" => &["t", "v", "scale", "kind", "basis"],
        "f64" => &["t", "v", "bits"],
        "inf" => &["t", "sign"],
        "refusal" => &["t", "code", "title"],
        "enum" => &["t", "of", "v"],
        "interval" => &["t", "lo", "hi"],
        "counts" => &["t", "n", "pass", "fail", "not_run"],
        "not_run" => &["t", "reason"],
        "redacted" => &["t", "digest", "lane"],
        _ => return Err(CodecError::InvalidField("typed value tag")),
    };
    let mut required = keys.to_vec();
    if expectation {
        required.push("src");
    }
    shape(value, &required)?;
    if expectation {
        text(field(value, "src"), "expected.src")?;
    }
    match tag.as_str() {
        "bool" => {
            if !matches!(field(value, "v"), Value::Bool(_)) {
                return Err(CodecError::InvalidField("typed bool"));
            }
        }
        "list" => {
            let Value::Array(items) = field_mut(value, "v") else {
                return Err(CodecError::InvalidField("typed list"));
            };
            for item in items {
                typed_value(item, false, depth + 1)?;
            }
        }
        "map" => {
            let Value::Object(items) = field_mut(value, "v") else {
                return Err(CodecError::InvalidField("typed map"));
            };
            items.sort_by(|a, b| a.0.cmp(&b.0));
            for (_, item) in items {
                typed_value(item, false, depth + 1)?;
            }
        }
        "interval" => {
            typed_value(field_mut(value, "lo"), false, depth + 1)?;
            typed_value(field_mut(value, "hi"), false, depth + 1)?;
        }
        _ => {
            for key in keys.iter().skip(1) {
                if *key == "scale" {
                    if unsigned(field(value, key), "exact.scale")?
                        > u64::from(crate::qty::MAX_SCALE)
                    {
                        return Err(CodecError::InvalidField("exact.scale"));
                    }
                } else {
                    text(field(value, key), key)?;
                }
            }
        }
    }
    match tag.as_str() {
        "int" => decimal(text(field(value, "v"), "int.v")?, true, "int.v")?,
        "exact" => {
            let mantissa = text(field(value, "v"), "exact.v")?;
            decimal(mantissa, true, "exact.v")?;
            mantissa
                .parse::<i128>()
                .map_err(|_| CodecError::InvalidField("exact.v"))?;
        }
        "counts" => {
            for key in ["n", "pass", "fail", "not_run"] {
                decimal(text(field(value, key), key)?, false, key)?;
            }
        }
        "f64" => {
            let spelling = text(field(value, "v"), "f64.v")?;
            if spelling.trim() != spelling || spelling.starts_with('+') {
                return Err(CodecError::NonCanonical("f64.v"));
            }
            let number = spelling
                .parse::<f64>()
                .map_err(|_| CodecError::InvalidField("f64.v"))?;
            if !number.is_finite() {
                return Err(CodecError::InvalidField("f64.v"));
            }
            crate::encode_f64(number)?;
            let fixed = number.to_string();
            let scientific = format!("{number:e}");
            let canonical = if scientific.len() < fixed.len() {
                &scientific
            } else {
                &fixed
            };
            if spelling != canonical {
                return Err(CodecError::NonCanonical("f64.v"));
            }
            let bits = text(field(value, "bits"), "f64.bits")?;
            if bits.len() != 16
                || !bits
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            {
                return Err(CodecError::InvalidField("f64.bits"));
            }
            if u64::from_str_radix(bits, 16).map_err(|_| CodecError::InvalidField("f64.bits"))?
                != number.to_bits()
            {
                return Err(CodecError::InvalidField("f64.bits"));
            }
        }
        "inf" => {
            if !["+", "-"].contains(&text(field(value, "sign"), "inf.sign")?) {
                return Err(CodecError::InvalidField("inf.sign"));
            }
        }
        "digest" => digest(text(field(value, "v"), "digest.v")?, false)?,
        "str" => {
            if text(field(value, "v"), "str.v")?.len() > 4096 {
                return Err(CodecError::LengthLimit {
                    declared: text(field(value, "v"), "str.v")?.len(),
                    maximum: 4096,
                });
            }
        }
        "redacted" => {
            for key in ["digest", "lane"] {
                digest(text(field(value, key), key)?, true)?;
            }
        }
        "refusal" => refusal_code(text(field(value, "code"), "refusal.code")?)?,
        _ => {}
    }
    Ok(())
}

fn decimal(value: &str, signed: bool, field: &'static str) -> Result<(), CodecError> {
    let digits = if signed {
        value.strip_prefix('-').unwrap_or(value)
    } else {
        value
    };
    if digits.is_empty()
        || !digits.bytes().all(|b| b.is_ascii_digit())
        || (digits.len() > 1 && digits.starts_with('0'))
        || value == "-0"
    {
        return Err(CodecError::NonCanonical(field));
    }
    Ok(())
}

fn digest(value: &str, blake_only: bool) -> Result<(), CodecError> {
    let hex = value
        .strip_prefix("blake3:")
        .or_else(|| {
            if blake_only {
                None
            } else {
                value.strip_prefix("sha256:")
            }
        })
        .ok_or(CodecError::InvalidField("digest"))?;
    if hex.len() != 64
        || !hex
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(CodecError::InvalidField("digest"));
    }
    Ok(())
}

fn refusal_code(value: &str) -> Result<(), CodecError> {
    let suffix = value
        .strip_prefix("FPLINE-REF-")
        .ok_or(CodecError::InvalidField("refusal.code"))?;
    if suffix.len() != 3 || !suffix.bytes().all(|b| b.is_ascii_digit()) {
        return Err(CodecError::InvalidField("refusal.code"));
    }
    Ok(())
}

fn execution(value: &mut Value) -> Result<(), CodecError> {
    shape(
        value,
        &[
            "bin",
            "bin_digest",
            "argv",
            "env",
            "exit",
            "signal",
            "outcome",
            "envelope_digest",
            "envelope_event",
            "anchor_before",
            "anchor_after",
            "certs",
        ],
    )?;
    for name in ["bin", "bin_digest", "outcome"] {
        text(field(value, name), name)?;
    }
    for name in [
        "envelope_digest",
        "envelope_event",
        "anchor_before",
        "anchor_after",
    ] {
        optional_text(field(value, name), name)?;
    }
    for name in ["exit", "signal"] {
        let number = field(value, name);
        if *number != Value::Null {
            unsigned(number, name)?;
        }
    }
    for name in ["argv", "certs"] {
        let Value::Array(items) = field(value, name) else {
            return Err(CodecError::InvalidField(name));
        };
        for item in items {
            text(item, name)?;
        }
    }
    string_map(field_mut(value, "env"), "exec.env")
}

fn parse_json(bytes: &[u8]) -> Result<Value, CodecError> {
    parse_document(bytes, false, MAX_RECORD_BYTES)
}

/// Bounded source-document profile with JSON whitespace between tokens.
/// It preserves number spellings and rejects duplicate object keys.
pub fn parse_source_json(bytes: &[u8]) -> Result<Value, CodecError> {
    parse_document(bytes, true, MAX_RECORD_BYTES)
}

/// A crash pack embeds a sequence of records. Bound the outer JSON by the
/// full log budget, keeping single-record decoding and source JSON unchanged.
/// The caller must still validate the pack's fields and each embedded record.
pub fn parse_crash_pack_json(bytes: &[u8]) -> Result<Value, CodecError> {
    parse_document(bytes, true, MAX_LOG_BYTES)
}

fn parse_document(bytes: &[u8], allow_whitespace: bool, maximum: usize) -> Result<Value, CodecError> {
    if bytes.len() > maximum {
        return Err(CodecError::LengthLimit { declared: bytes.len(), maximum });
    }
    let source = std::str::from_utf8(bytes).map_err(|_| CodecError::InvalidUtf8)?;
    let mut parser = Parser { source, pos: 0, allow_whitespace };
    let value = parser.value(0)?;
    parser.space();
    if parser.pos != bytes.len() {
        return Err(CodecError::TrailingBytes);
    }
    Ok(value)
}

struct Parser<'a> {
    allow_whitespace: bool,
    source: &'a str,
    pos: usize,
}

impl Parser<'_> {
    fn space(&mut self) {
        if self.allow_whitespace {
            while matches!(self.byte(), Some(b' ' | b'\t' | b'\r' | b'\n')) { self.pos += 1; }
        }
    }

    fn error(&self) -> CodecError {
        CodecError::InvalidJson { offset: self.pos }
    }

    fn byte(&self) -> Option<u8> {
        self.source.as_bytes().get(self.pos).copied()
    }

    fn consume(&mut self, byte: u8) -> Result<(), CodecError> {
        if self.byte() != Some(byte) {
            return Err(self.error());
        }
        self.pos += 1;
        Ok(())
    }

    fn value(&mut self, depth: usize) -> Result<Value, CodecError> {
        self.space();
        if depth > MAX_DEPTH {
            return Err(CodecError::DepthLimit);
        }
        match self.byte() {
            Some(b'n') => {
                self.literal("null")?;
                Ok(Value::Null)
            }
            Some(b't') => {
                self.literal("true")?;
                Ok(Value::Bool(true))
            }
            Some(b'f') => {
                self.literal("false")?;
                Ok(Value::Bool(false))
            }
            Some(b'"') => self.string().map(Value::String),
            Some(b'[') => {
                self.pos += 1;
                let mut items = Vec::new();
                self.space();
                if self.byte() == Some(b']') {
                    self.pos += 1;
                    return Ok(Value::Array(items));
                }
                loop {
                    items.push(self.value(depth + 1)?);
                    self.space();
                    if self.byte() == Some(b']') {
                        self.pos += 1;
                        break;
                    }
                    self.consume(b',')?;
                }
                Ok(Value::Array(items))
            }
            Some(b'{') => {
                self.pos += 1;
                let mut entries = Vec::new();
                let mut names = BTreeSet::new();
                self.space();
                if self.byte() == Some(b'}') {
                    self.pos += 1;
                    return Ok(Value::Object(entries));
                }
                loop {
                    self.space();
                    let key = self.string()?;
                    if !names.insert(key.clone()) {
                        return Err(CodecError::DuplicateKey);
                    }
                    self.space();
                    self.consume(b':')?;
                    entries.push((key, self.value(depth + 1)?));
                    self.space();
                    if self.byte() == Some(b'}') {
                        self.pos += 1;
                        break;
                    }
                    self.consume(b',')?;
                }
                Ok(Value::Object(entries))
            }
            Some(b'-' | b'0'..=b'9') => self.number().map(Value::Number),
            _ => Err(self.error()),
        }
    }

    fn literal(&mut self, literal: &str) -> Result<(), CodecError> {
        if !self.source[self.pos..].starts_with(literal) {
            return Err(self.error());
        }
        self.pos += literal.len();
        Ok(())
    }

    fn string(&mut self) -> Result<String, CodecError> {
        self.consume(b'"')?;
        let mut out = String::new();
        loop {
            match self.byte() {
                Some(b'"') => {
                    self.pos += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    self.pos += 1;
                    let escape = self.byte().ok_or_else(|| self.error())?;
                    self.pos += 1;
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let first = self.hex4()?;
                            let scalar = if (0xd800..=0xdbff).contains(&first) {
                                self.consume(b'\\')?;
                                self.consume(b'u')?;
                                let last = self.hex4()?;
                                if !(0xdc00..=0xdfff).contains(&last) {
                                    return Err(self.error());
                                }
                                0x10000 + ((first - 0xd800) << 10) + last - 0xdc00
                            } else {
                                first
                            };
                            out.push(char::from_u32(scalar).ok_or_else(|| self.error())?);
                        }
                        _ => return Err(self.error()),
                    }
                }
                Some(0..=31) | None => return Err(self.error()),
                Some(_) => {
                    let ch = self.source[self.pos..]
                        .chars()
                        .next()
                        .ok_or_else(|| self.error())?;
                    self.pos += ch.len_utf8();
                    out.push(ch);
                }
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, CodecError> {
        let mut n = 0;
        for _ in 0..4 {
            let b = self.byte().ok_or_else(|| self.error())?;
            let digit = match b {
                b'0'..=b'9' => b - b'0',
                b'a'..=b'f' => b - b'a' + 10,
                b'A'..=b'F' => b - b'A' + 10,
                _ => return Err(self.error()),
            };
            n = (n << 4) | u32::from(digit);
            self.pos += 1;
        }
        Ok(n)
    }

    fn number(&mut self) -> Result<String, CodecError> {
        let start = self.pos;
        if self.byte() == Some(b'-') {
            self.pos += 1;
        }
        match self.byte() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                while matches!(self.byte(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err(self.error()),
        }
        if self.byte() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.byte(), Some(b'0'..=b'9')) {
                return Err(self.error());
            }
            while matches!(self.byte(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.byte(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.byte(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.byte(), Some(b'0'..=b'9')) {
                return Err(self.error());
            }
            while matches!(self.byte(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let spelling = &self.source[start..self.pos];
        let significand = spelling.split(['e', 'E']).next().expect("nonempty number");
        if spelling.starts_with('-') && significand.bytes().all(|b| matches!(b, b'-' | b'.' | b'0'))
        {
            return Err(CodecError::NonCanonical("negative zero"));
        }
        Ok(spelling.to_owned())
    }
}

fn json_bytes(value: &Value) -> Result<Vec<u8>, CodecError> {
    let mut writer = Writer { out: String::new() };
    writer.value(value, 0)?;
    Ok(writer.out.into_bytes())
}

fn sort_object_keys(value: &Value, depth: usize) -> Result<Value, CodecError> {
    if depth > MAX_DEPTH {
        return Err(CodecError::DepthLimit);
    }
    match value {
        Value::Array(items) => Ok(Value::Array(
            items
                .iter()
                .map(|item| sort_object_keys(item, depth + 1))
                .collect::<Result<Vec<_>, _>>()?,
        )),
        Value::Object(entries) => {
            let mut sorted: Vec<(String, Value)> = entries
                .iter()
                .map(|(k, v)| Ok((k.clone(), sort_object_keys(v, depth + 1)?)))
                .collect::<Result<Vec<_>, CodecError>>()?;
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            Ok(Value::Object(sorted))
        }
        other => Ok(other.clone()),
    }
}

/// Encode a JSON value with recursively sorted object keys and bounded canonical spelling.
pub fn encode_sorted_json(value: &Value) -> Result<Vec<u8>, CodecError> {
    let sorted = sort_object_keys(value, 0)?;
    json_bytes(&sorted)
}

struct Writer {
    out: String,
}

impl Writer {
    fn push(&mut self, text: &str) -> Result<(), CodecError> {
        let length = self.out.len().saturating_add(text.len());
        if length > MAX_RECORD_BYTES {
            return Err(CodecError::LengthLimit {
                declared: length,
                maximum: MAX_RECORD_BYTES,
            });
        }
        self.out.push_str(text);
        Ok(())
    }

    fn value(&mut self, value: &Value, depth: usize) -> Result<(), CodecError> {
        if depth > MAX_DEPTH {
            return Err(CodecError::DepthLimit);
        }
        match value {
            Value::Null => self.push("null"),
            Value::Bool(true) => self.push("true"),
            Value::Bool(false) => self.push("false"),
            Value::Number(spelling) => {
                let mut parser = Parser {
                    source: spelling,
                    pos: 0,
                    allow_whitespace: false,
                };
                parser.number()?;
                if parser.pos != spelling.len() {
                    return Err(CodecError::InvalidField("JSON number"));
                }
                self.push(spelling)
            }
            Value::String(text) => self.string(text),
            Value::Array(items) => {
                self.push("[")?;
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        self.push(",")?;
                    }
                    self.value(item, depth + 1)?;
                }
                self.push("]")
            }
            Value::Object(entries) => {
                let mut seen = BTreeSet::new();
                self.push("{")?;
                for (index, (key, value)) in entries.iter().enumerate() {
                    if !seen.insert(key) {
                        return Err(CodecError::DuplicateKey);
                    }
                    if index > 0 {
                        self.push(",")?;
                    }
                    self.string(key)?;
                    self.push(":")?;
                    self.value(value, depth + 1)?;
                }
                self.push("}")
            }
        }
    }

    fn string(&mut self, text: &str) -> Result<(), CodecError> {
        if text.len() > MAX_RECORD_BYTES {
            return Err(CodecError::LengthLimit {
                declared: text.len(),
                maximum: MAX_RECORD_BYTES,
            });
        }
        if !unicode::is_nfc(text) {
            return Err(CodecError::NonCanonical("non-NFC string"));
        }
        self.push("\"")?;
        for ch in text.chars() {
            match ch {
                '"' => self.push("\\\"")?,
                '\\' => self.push("\\\\")?,
                '\u{8}' => self.push("\\b")?,
                '\u{c}' => self.push("\\f")?,
                '\n' => self.push("\\n")?,
                '\r' => self.push("\\r")?,
                '\t' => self.push("\\t")?,
                '\u{0}'..='\u{1f}' => self.push(&format!("\\u{:04x}", ch as u32))?,
                _ => self.push(ch.encode_utf8(&mut [0; 4]))?,
            }
        }
        self.push("\"")
    }
}

#[cfg(test)]
mod scalar_tests {
    use super::{is_valid_run_id, is_valid_ts, is_valid_u64_str};

    #[test]
    fn crash_pack_budget_does_not_change_record_limits() {
        use super::{CodecError, MAX_LOG_BYTES, MAX_RECORD_BYTES, parse_crash_pack_json, parse_source_json};

        let mut bytes = br#"{"log_prefix":[]}"#.to_vec();
        bytes.resize(MAX_RECORD_BYTES + 1, b' ');
        assert!(parse_crash_pack_json(&bytes).is_ok());
        assert!(matches!(parse_source_json(&bytes),
            Err(CodecError::LengthLimit { maximum: MAX_RECORD_BYTES, .. })));
        assert!(parse_crash_pack_json(br#"{"seeds":[],"seeds":[]}"#).is_err());
        bytes.resize(MAX_LOG_BYTES + 1, b' ');
        assert!(matches!(parse_crash_pack_json(&bytes),
            Err(CodecError::LengthLimit { maximum: MAX_LOG_BYTES, .. })));
    }

    #[test]
    fn review_scalar_boundaries() {
        assert!(is_valid_ts("2000-02-29T23:59:59.999Z"));
        for ts in [
            "0000-01-01T00:00:00.000Z",
            "1900-02-29T00:00:00.000Z",
            "2026-02-30T00:00:00.000Z",
            "2026-04-31T00:00:00.000Z",
            "2026-04-30T24:00:00.000Z",
            "2026-04-30T00:00:00.00Z",
            "2026-04-30T00:00:00.0éZ",
        ] {
            assert!(!is_valid_ts(ts), "{ts}");
        }
        for value in ["0", "18446744073709551615"] {
            assert!(is_valid_u64_str(value));
        }
        for value in ["", "-1", "+1", "01", "1.0", "18446744073709551616"] {
            assert!(!is_valid_u64_str(value), "{value}");
        }
        assert!(is_valid_run_id("BD-076.1"));
        assert!(is_valid_run_id(&"a".repeat(128)));
        assert!(!is_valid_run_id(&"a".repeat(129)));
        assert!(!is_valid_run_id("short"));
        assert!(!is_valid_run_id("BD-076 1"));
    }
}
