//! `FMT-TESTLOG-1` (`fpline.testlog/1`) E2E harness: typed writer, lane-aware redaction,
//! real-binary `§44.2` execution capture, V-01..V-22 validator, canonical `trace_digest`,
//! first-divergence diff, CAS-stored crash pack + replay, JSON Schema generator, and CLI
//! dispatcher (`BD-042`, `§57.2`).
//!
//! No standalone `[[bin]]` target is declared in `Cargo.toml` (`autobins = false`) to comply
//! with the `D-32` binary allowlist (`xtask check-names`); `cli_dispatch` is exposed as a
//! library entrypoint and via `#[ignore]` integration probe tests (`tests/e2e_bd_042.rs`).

pub mod schema;
pub mod validator;
use validator::ValidationMode;

pub use schema::{SCHEMA_ID, testlog_json_schema};
pub use validator::{
    RuleId, ValidationContext, ValidationFailure, ValidationReport, is_secret_hit,
    validate_log_bytes,
};

use crate::oracle::{open_regular_bounded_opt, read_regular_bounded_opt};
use fpline_claim::Label;
use fpline_core::Digest;
use fpline_core::hash::{Hasher, hash};
use fpline_envelope::{Envelope, Event, ExitCode, JsonValue as EnvJson, validate_ndjson};
use fpline_formats::testlog::{
    KEYS, MAX_LOG_BYTES, MAX_RECORD_BYTES, Record, SCHEMA, Value, decode, encode,
    parse_crash_pack_json, parse_source_json,
};
use fpline_formats::unicode::is_nfc;
use fpline_object::CasStore;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Maximum stdout/stderr bytes captured per real-binary execution (`4 MiB`).
pub const MAX_EXEC_CAPTURE_BYTES: usize = 4 * 1024 * 1024;
/// Maximum binary size hashed into `exec.bin_digest` (`2 GiB`; a Linux debug build passes 256 MiB).
pub const MAX_BINARY_HASH_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// Built-in allowed product/dev binary names for `exec.bin`.
pub const BUILTIN_EXEC_BINS: [&str; 4] = ["fpline", "fplined", "fpline-scored", "xtask"];
/// Mandatory member keys inside a CAS crash-pack object (`V-21`).
pub const CRASH_PACK_KEYS: [&str; 9] = [
    "argvs",
    "binary_digests",
    "fault_recipe",
    "log_prefix",
    "manifest",
    "registry_digest",
    "reproduce",
    "schedule_id",
    "seeds",
];

/// Errors from `fpline-coupon::testlog` writer, digester, CAS, or replay operations.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TestlogError {
    Codec(String),
    InvalidValue(String),
    ValidationFailed(Box<ValidationReport>),
    Cas(String),
    Io(String),
    Replay(String),
}

impl fmt::Display for TestlogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Codec(m) => write!(f, "testlog codec error: {m}"),
            Self::InvalidValue(m) => write!(f, "invalid testlog value: {m}"),
            Self::ValidationFailed(rep) => {
                let first = rep
                    .failures
                    .first()
                    .map_or("unknown", |x| x.rule.as_str());
                write!(f, "log_invalid:{first} ({} failure(s))", rep.failures.len())
            }
            Self::Cas(m) => write!(f, "testlog CAS error: {m}"),
            Self::Io(m) => write!(f, "testlog I/O error: {m}"),
            Self::Replay(m) => write!(f, "crash-pack replay error: {m}"),
        }
    }
}

impl std::error::Error for TestlogError {}

/// Write compact RFC 8259 JSON string escaping (matches `fpline-formats::testlog` & `testlog_v1.py`).
pub fn push_json_str(out: &mut String, s: &str) {
    use fmt::Write as _;
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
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

/// Serialize a neutral [`Value`] to compact canonical UTF-8 JSON bytes preserving entry order.
pub fn write_value_json(out: &mut String, v: &Value) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => out.push_str(n),
        Value::String(s) => push_json_str(out, s),
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_value_json(out, item);
            }
            out.push(']');
        }
        Value::Object(entries) => {
            out.push('{');
            for (i, (k, val)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                push_json_str(out, k);
                out.push(':');
                write_value_json(out, val);
            }
            out.push('}');
        }
    }
}

/// Encode `inputs` (sorted map role -> digest) into canonical `blake3:<64hex>` `inputs_digest`.
pub fn inputs_digest(inputs: &BTreeMap<String, String>) -> Result<String, TestlogError> {
    let mut s = String::from("{");
    for (i, (k, v)) in inputs.iter().enumerate() {
        if !is_nfc(k) || !is_nfc(v) {
            return Err(TestlogError::InvalidValue(
                "non-NFC key or value in inputs".to_owned(),
            ));
        }
        if i > 0 {
            s.push(',');
        }
        push_json_str(&mut s, k);
        s.push(':');
        push_json_str(&mut s, v);
    }
    s.push('}');
    Ok(format!("blake3:{}", hash(s.as_bytes()).to_hex()))
}

/// Format a non-negative duration as canonical JSON `elapsed_ms` (at most 3 decimal places).
#[must_use]
pub fn format_elapsed_ms(dur: Duration) -> String {
    let micros = dur.as_micros();
    let whole = micros / 1_000;
    let frac = (micros % 1_000) as u64;
    if frac == 0 {
        return whole.to_string();
    }
    let s = format!("{frac:03}");
    format!("{whole}.{}", s.trim_end_matches('0'))
}

/// Return true if a formatted `f64` value has canonical shortest round-trip spelling (rejects `NaN`, `-0.0`, `inf`).
pub fn canonical_f64_parts(x: f64) -> Result<(String, String), TestlogError> {
    if !x.is_finite() {
        return Err(TestlogError::InvalidValue(
            "non-finite f64 must use TypedValue::Inf; NaN is forbidden (V-17)".to_owned(),
        ));
    }
    if x.to_bits() == (-0.0f64).to_bits() {
        return Err(TestlogError::InvalidValue(
            "negative zero (-0.0) is forbidden in canonical testlog (V-17)".to_owned(),
        ));
    }
    let fixed = x.to_string();
    let sci = format!("{x:e}");
    let v = if sci.len() < fixed.len() { sci } else { fixed };
    Ok((v, format!("{:016x}", x.to_bits())))
}

/// All 15 `fpline.testlog/1` typed value forms (`§57.2`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TypedValue {
    Int(String),
    Exact {
        v: String,
        scale: u8,
        kind: String,
        basis: String,
    },
    F64 {
        v: String,
        bits: String,
    },
    Inf {
        positive: bool,
    },
    Bool(bool),
    Str(String),
    Digest(String),
    Refusal {
        code: String,
        title: String,
    },
    Enum {
        of: String,
        v: String,
    },
    Interval {
        lo: Box<Self>,
        hi: Box<Self>,
    },
    Counts {
        n: u64,
        pass: u64,
        fail: u64,
        not_run: u64,
    },
    List(Vec<Self>),
    Map(BTreeMap<String, Self>),
    NotRun {
        reason: String,
    },
    Redacted {
        digest: String,
        lane: String,
    },
}

impl TypedValue {
    #[must_use]
    pub fn from_i128(n: i128) -> Self {
        Self::Int(n.to_string())
    }

    #[must_use]
    pub fn from_u64(n: u64) -> Self {
        Self::Int(n.to_string())
    }

    pub fn from_f64(x: f64) -> Result<Self, TestlogError> {
        let (v, bits) = canonical_f64_parts(x)?;
        Ok(Self::F64 { v, bits })
    }

    #[must_use]
    pub fn exact(mantissa: i128, scale: u8, kind: impl Into<String>, basis: impl Into<String>) -> Self {
        Self::Exact {
            v: mantissa.to_string(),
            scale,
            kind: kind.into(),
            basis: basis.into(),
        }
    }

    #[must_use]
    pub const fn inf(positive: bool) -> Self {
        Self::Inf { positive }
    }

    /// Apply lane-aware confidentiality redaction using `fpline-claim`'s [`Label`] (`PO-CORE-02`).
    /// Any non-public label (carrying any restriction) emits `{"t":"redacted","digest":...,"lane":...}`.
    #[must_use]
    pub fn redact_for_label(self, label: &Label) -> Self {
        if label.is_public() {
            return self;
        }
        let mut raw = String::new();
        write_value_json(&mut raw, &self.to_value());
        Self::Redacted {
            digest: format!("blake3:{}", hash(raw.as_bytes()).to_hex()),
            lane: format!("blake3:{}", label.digest().to_hex()),
        }
    }

    /// Encode as a neutral `fpline_formats::testlog::Value` in canonical field order.
    #[must_use]
    pub fn to_value(&self) -> Value {
        match self {
            Self::Int(v) => Value::Object(vec![("t".into(), Value::string("int")), ("v".into(), Value::string(v))]),
            Self::Exact { v, scale, kind, basis } => Value::Object(vec![
                ("t".into(), Value::string("exact")),
                ("v".into(), Value::string(v)),
                ("scale".into(), Value::unsigned(u64::from(*scale))),
                ("kind".into(), Value::string(kind)),
                ("basis".into(), Value::string(basis)),
            ]),
            Self::F64 { v, bits } => Value::Object(vec![
                ("t".into(), Value::string("f64")),
                ("v".into(), Value::string(v)),
                ("bits".into(), Value::string(bits)),
            ]),
            Self::Inf { positive } => Value::Object(vec![
                ("t".into(), Value::string("inf")),
                ("sign".into(), Value::string(if *positive { "+" } else { "-" })),
            ]),
            Self::Bool(b) => Value::Object(vec![("t".into(), Value::string("bool")), ("v".into(), Value::Bool(*b))]),
            Self::Str(s) => Value::Object(vec![("t".into(), Value::string("str")), ("v".into(), Value::string(s))]),
            Self::Digest(d) => Value::Object(vec![("t".into(), Value::string("digest")), ("v".into(), Value::string(d))]),
            Self::Refusal { code, title } => Value::Object(vec![
                ("t".into(), Value::string("refusal")),
                ("code".into(), Value::string(code)),
                ("title".into(), Value::string(title)),
            ]),
            Self::Enum { of, v } => Value::Object(vec![
                ("t".into(), Value::string("enum")),
                ("of".into(), Value::string(of)),
                ("v".into(), Value::string(v)),
            ]),
            Self::Interval { lo, hi } => Value::Object(vec![
                ("t".into(), Value::string("interval")),
                ("lo".into(), lo.to_value()),
                ("hi".into(), hi.to_value()),
            ]),
            Self::Counts { n, pass, fail, not_run } => Value::Object(vec![
                ("t".into(), Value::string("counts")),
                ("n".into(), Value::string(n.to_string())),
                ("pass".into(), Value::string(pass.to_string())),
                ("fail".into(), Value::string(fail.to_string())),
                ("not_run".into(), Value::string(not_run.to_string())),
            ]),
            Self::List(items) => Value::Object(vec![
                ("t".into(), Value::string("list")),
                ("v".into(), Value::Array(items.iter().map(Self::to_value).collect())),
            ]),
            Self::Map(m) => Value::Object(vec![
                ("t".into(), Value::string("map")),
                ("v".into(), Value::Object(m.iter().map(|(k, v)| (k.clone(), v.to_value())).collect())),
            ]),
            Self::NotRun { reason } => Value::Object(vec![
                ("t".into(), Value::string("not_run")),
                ("reason".into(), Value::string(reason)),
            ]),
            Self::Redacted { digest, lane } => Value::Object(vec![
                ("t".into(), Value::string("redacted")),
                ("digest".into(), Value::string(digest)),
                ("lane".into(), Value::string(lane)),
            ]),
        }
    }

    /// Attach mandatory `expected.src` provenance key (`oracle:`, `fixture:`, `gate_row:`, `spec:`).
    #[must_use]
    pub fn to_expected_value(&self, src: &str) -> Value {
        let mut val = self.to_value();
        if let Value::Object(ref mut entries) = val {
            entries.push(("src".into(), Value::string(src)));
        }
        val
    }
}

/// Tagged top-level `seed` union (`fpline.testlog/1`). Raw sealed seeds never enter logs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Seed {
    None,
    Lab(u64),
    Generator {
        value: u64,
        range: Option<(u64, u64)>,
    },
    Fixture(String),
    Commitment(String),
}

impl Seed {
    #[must_use]
    pub fn to_value(&self) -> Value {
        match self {
            Self::None => Value::Object(vec![("kind".into(), Value::string("none")), ("value".into(), Value::Null)]),
            Self::Lab(s) => Value::Object(vec![("kind".into(), Value::string("lab")), ("value".into(), Value::string(s.to_string()))]),
            Self::Generator { value, range: None } => Value::Object(vec![
                ("kind".into(), Value::string("generator")),
                ("value".into(), Value::string(value.to_string())),
            ]),
            Self::Generator { value, range: Some((lo, hi)) } => Value::Object(vec![
                ("kind".into(), Value::string("generator")),
                ("value".into(), Value::string(value.to_string())),
                (
                    "range".into(),
                    Value::Object(vec![
                        ("lo".into(), Value::string(lo.to_string())),
                        ("hi".into(), Value::string(hi.to_string())),
                    ]),
                ),
            ]),
            Self::Fixture(s) => Value::Object(vec![("kind".into(), Value::string("fixture")), ("value".into(), Value::string(s))]),
            Self::Commitment(c) => Value::Object(vec![("kind".into(), Value::string("commitment")), ("value".into(), Value::string(c))]),
        }
    }
}

/// The five `§44.2` process execution outcome classes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExecOutcome {
    Envelope,
    ExitNoEnvelope,
    Signal,
    TransportLoss,
    IndeterminateWrite,
}

impl ExecOutcome {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Envelope => "envelope",
            Self::ExitNoEnvelope => "exit_no_envelope",
            Self::Signal => "signal",
            Self::TransportLoss => "transport_loss",
            Self::IndeterminateWrite => "indeterminate_write",
        }
    }

    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "envelope" => Some(Self::Envelope),
            "exit_no_envelope" => Some(Self::ExitNoEnvelope),
            "signal" => Some(Self::Signal),
            "transport_loss" => Some(Self::TransportLoss),
            "indeterminate_write" => Some(Self::IndeterminateWrite),
            _ => None,
        }
    }
}

/// Real-binary execution record (`exec` field of `fpline.testlog/1`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExecRecord {
    pub bin: String,
    pub bin_digest: String,
    pub argv: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub exit: Option<u64>,
    pub signal: Option<u64>,
    pub outcome: ExecOutcome,
    pub envelope_digest: Option<String>,
    pub envelope_event: Option<String>,
    pub anchor_before: Option<String>,
    pub anchor_after: Option<String>,
    pub certs: Vec<String>,
}

impl ExecRecord {
    #[must_use]
    pub fn to_value(&self) -> Value {
        Value::Object(vec![
            ("bin".into(), Value::string(&self.bin)),
            ("bin_digest".into(), Value::string(&self.bin_digest)),
            ("argv".into(), Value::Array(self.argv.iter().map(Value::string).collect())),
            ("env".into(), Value::Object(self.env.iter().map(|(k, v)| (k.clone(), Value::string(v))).collect())),
            ("exit".into(), self.exit.map_or(Value::Null, Value::unsigned)),
            ("signal".into(), self.signal.map_or(Value::Null, Value::unsigned)),
            ("outcome".into(), Value::string(self.outcome.as_str())),
            ("envelope_digest".into(), self.envelope_digest.as_deref().map_or(Value::Null, Value::string)),
            ("envelope_event".into(), self.envelope_event.as_deref().map_or(Value::Null, Value::string)),
            ("anchor_before".into(), self.anchor_before.as_deref().map_or(Value::Null, Value::string)),
            ("anchor_after".into(), self.anchor_after.as_deref().map_or(Value::Null, Value::string)),
            ("certs".into(), Value::Array(self.certs.iter().map(Value::string).collect())),
        ])
    }
}

/// Captured real-binary invocation output plus `§44.2` classification.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExecCapture {
    pub record: ExecRecord,
    pub refusal: Option<(String, String)>,
    pub suggested_decision: &'static str,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub elapsed_ms: String,
}

/// True if an environment variable key name looks secret-bearing (`V-14`).
#[must_use]
pub fn is_secret_env_key(k: &str) -> bool {
    let upper = k.to_ascii_uppercase();
    ["TOKEN", "SECRET", "PASS", "KEY", "CREDENTIAL", "SEED"]
        .iter()
        .any(|bad| upper.contains(bad))
}

/// True if an environment key is allowed in `exec.env` (`TZ`, `LANG`, or non-secret `FPLINE_*`).
#[must_use]
pub fn is_allowed_env_key(k: &str) -> bool {
    if matches!(k, "TZ" | "LANG") {
        return true;
    }
    k.starts_with("FPLINE_") && !is_secret_env_key(k)
}

/// Compute `blake3:<64hex>` digest of a regular binary file using symlink-safe bounded I/O.
pub fn hash_binary_file(path: &Path) -> Result<String, TestlogError> {
    let mut file = open_regular_bounded_opt(path, MAX_BINARY_HASH_BYTES, "binary")
        .map_err(|e| TestlogError::Io(e.to_string()))?
        .ok_or_else(|| TestlogError::Io(format!("binary not found: {}", path.display())))?
        .take(MAX_BINARY_HASH_BYTES + 1);
    let (mut hasher, mut chunk, mut total) = (Hasher::new(), vec![0; 1 << 20], 0);
    loop {
        match file.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                hasher.update(&chunk[..n]);
                total += n as u64;
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(TestlogError::Io(format!("read binary {}: {e}", path.display()))),
        }
    }
    if total > MAX_BINARY_HASH_BYTES {
        return Err(TestlogError::Io(format!("binary exceeds {MAX_BINARY_HASH_BYTES}-byte limit")));
    }
    Ok(format!("blake3:{}", hasher.finalize().to_hex()))
}

fn collect_certs_from_env(env: &Envelope) -> Vec<String> {
    fn walk(v: &EnvJson, out: &mut BTreeSet<String>) {
        match v {
            EnvJson::String(s) if s.starts_with("cert_") && s.len() > 5 => {
                out.insert(s.clone());
            }
            EnvJson::Array(arr) => {
                for x in arr {
                    walk(x, out);
                }
            }
            EnvJson::Object(map) => {
                for x in map.values() {
                    walk(x, out);
                }
            }
            _ => {}
        }
    }
    let mut set = BTreeSet::new();
    if let Ok(v) = env.to_value() {
        walk(&v, &mut set);
    }
    set.into_iter().collect()
}

/// Classify raw process exit/signal + stdout bytes into the exact five `§44.2` outcomes.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn classify_exec_output(
    bin: &str,
    bin_digest: &str,
    argv: Vec<String>,
    env: BTreeMap<String, String>,
    exit: Option<u64>,
    signal: Option<u64>,
    stdout: &[u8],
    is_keyed_write: bool,
    anchor_before: Option<String>,
) -> (ExecRecord, Option<(String, String)>, &'static str) {
    classify_exec_output_inner(
        bin,
        bin_digest,
        argv,
        env,
        exit,
        signal,
        stdout,
        false,
        is_keyed_write,
        anchor_before,
    )
}

#[allow(clippy::too_many_arguments)]
fn classify_exec_output_inner(
    bin: &str,
    bin_digest: &str,
    argv: Vec<String>,
    env: BTreeMap<String, String>,
    exit: Option<u64>,
    signal: Option<u64>,
    stdout: &[u8],
    stdout_truncated: bool,
    is_keyed_write: bool,
    anchor_before: Option<String>,
) -> (ExecRecord, Option<(String, String)>, &'static str) {
    let parsed_env = if !stdout_truncated && !stdout.is_empty() && stdout.ends_with(b"\n") {
        validate_ndjson(stdout).ok()
    } else {
        None
    };
    let mut non_empty = stdout
        .split(|&b| b == b'\n')
        .map(<[u8]>::trim_ascii)
        .filter(|ln| !ln.is_empty())
        .peekable();
    let looks_progress_only = stdout.ends_with(b"\n")
        && non_empty.peek().is_some()
        && non_empty.all(|ln| {
            parse_source_json(ln)
                .ok()
                .and_then(|v| v.get("event").and_then(Value::as_str).map(|ev| ev == "progress"))
                .unwrap_or(false)
        });
    let looks_truncated_ndjson = stdout_truncated
        || looks_progress_only
        || (!stdout.is_empty()
            && stdout.starts_with(b"{")
            && (!stdout.ends_with(b"\n")
                || stdout
                    .split_inclusive(|&b| b == b'\n')
                    .next_back()
                    .is_some_and(|ln| ln.starts_with(b"{") && !ln.trim_ascii_end().ends_with(b"}"))));

    let valid_designed_exit = exit.is_some_and(|c| c == 0 || (2..=9).contains(&c));
    if signal.is_none()
        && valid_designed_exit
        && let Some(envelope) = parsed_env
    {
        let ev_str = envelope.event().as_str().to_owned();
        let refusals = fpline_registry::canonical::CanonicalRefusals::embedded();
        let ev_ok = match (envelope.event(), exit) {
            (Event::Result, Some(0)) => true,
            // A usage error: no refusal is registered at exit 2, so the command line answers with a diagnostic.
            (Event::Result, Some(2)) => bin == "fpline" && envelope.verb() == "faceplate.diagnostic",
            (Event::Refusal, Some(c)) if (2..=9).contains(&c) => {
                envelope.refusal().is_some_and(|rf| {
                    refusals.tombstone(rf.code()).is_none()
                        && refusals.by_code(rf.code()).is_some_and(|row| {
                            u64::from(row.exit) == c
                                || (row.exit_display == "0/8" && (c == 0 || c == 8))
                        })
                })
            }
            _ => false,
        };
        if ev_ok {
            let refusal = envelope
                .refusal()
                .map(|r| (format!("FPLINE-REF-{:03}", r.code()), r.title().to_owned()));
            let decision = match envelope.event() {
                Event::Result if exit == Some(0) => "accepted",
                Event::Result => "refused",
                Event::Refusal => {
                    if exit == Some(9) {
                        "indeterminate"
                    } else {
                        "refused"
                    }
                }
                Event::Progress => "indeterminate",
            };
            let env_dig = format!("blake3:{}", hash(stdout).to_hex());
            let certs = collect_certs_from_env(&envelope);
            let anchor_after = envelope.anchor().map(ToOwned::to_owned);
            return (
                ExecRecord {
                    bin: bin.to_owned(),
                    bin_digest: bin_digest.to_owned(),
                    argv,
                    env,
                    exit,
                    signal: None,
                    outcome: ExecOutcome::Envelope,
                    envelope_digest: Some(env_dig),
                    envelope_event: Some(ev_str),
                    anchor_before,
                    anchor_after,
                    certs,
                },
                refusal,
                decision,
            );
        }
    }

    let (outcome, decision) = if is_keyed_write {
        (ExecOutcome::IndeterminateWrite, "indeterminate")
    } else if signal.is_some() {
        (ExecOutcome::Signal, "indeterminate")
    } else if looks_truncated_ndjson {
        (ExecOutcome::TransportLoss, "indeterminate")
    } else {
        (ExecOutcome::ExitNoEnvelope, "indeterminate")
    };

    (
        ExecRecord {
            bin: bin.to_owned(),
            bin_digest: bin_digest.to_owned(),
            argv,
            env,
            exit,
            signal,
            outcome,
            envelope_digest: None,
            envelope_event: None,
            anchor_before,
            anchor_after: None,
            certs: Vec::new(),
        },
        None,
        decision,
    )
}

fn read_pipe_bounded<R: Read>(mut reader: R, cap: usize) -> (Vec<u8>, bool) {
    let mut buf = Vec::new();
    let _ = reader.by_ref().take(cap as u64).read_to_end(&mut buf);
    let drained = std::io::copy(&mut reader, &mut std::io::sink()).unwrap_or(0);
    (buf, drained > 0)
}

/// Spawn a real binary with scrubbed `FPLINE_*` inheritance and filtered allow-listed `env`,
/// capture bounded stdout/stderr (draining excess bytes without blocking), and classify its
/// terminal outcome per `§44.2`.
#[allow(clippy::too_many_arguments)]
pub fn run_binary(
    bin_name: &str,
    bin_path: &Path,
    argv: &[&str],
    env_pairs: &BTreeMap<String, String>,
    is_keyed_write: bool,
    anchor_before: Option<String>,
    cwd: Option<&Path>,
) -> Result<ExecCapture, TestlogError> {
    let bin_digest = hash_binary_file(bin_path)?;
    let mut logged_env = BTreeMap::new();
    for (k, v) in env_pairs {
        if !is_allowed_env_key(k) {
            return Err(TestlogError::InvalidValue(format!(
                "exec.env key `{k}` is not allow-listed (FPLINE_* non-secret, TZ, LANG)"
            )));
        }
        logged_env.insert(k.clone(), v.clone());
    }
    let mut cmd = Command::new(bin_path);
    cmd.args(argv).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().starts_with("FPLINE_") {
            cmd.env_remove(&k);
        }
    }
    for (k, v) in &logged_env {
        cmd.env(k, v);
    }
    let t0 = Instant::now();
    let mut child = cmd
        .spawn()
        .map_err(|e| TestlogError::Io(format!("spawn {}: {e}", bin_path.display())))?;
    let out_pipe = child.stdout.take();
    let err_pipe = child.stderr.take();
    let err_thr = std::thread::spawn(move || {
        err_pipe.map_or_else(|| (Vec::new(), false), |p| read_pipe_bounded(p, MAX_EXEC_CAPTURE_BYTES))
    });
    let (stdout, stdout_truncated) = out_pipe
        .map_or_else(|| (Vec::new(), false), |p| read_pipe_bounded(p, MAX_EXEC_CAPTURE_BYTES));
    let status = child
        .wait()
        .map_err(|e| TestlogError::Io(format!("wait {}: {e}", bin_path.display())))?;
    let (stderr, _) = err_thr.join().unwrap_or_else(|_| (Vec::new(), false));
    let elapsed_ms = format_elapsed_ms(t0.elapsed());
    let exit = status.code().and_then(|c| u64::try_from(c).ok());
    #[cfg(unix)]
    let signal = {
        use std::os::unix::process::ExitStatusExt;
        status.signal().and_then(|s| u64::try_from(s).ok())
    };
    #[cfg(not(unix))]
    let signal: Option<u64> = None;
    let argv_owned: Vec<String> = argv.iter().map(|s| (*s).to_owned()).collect();
    let (record, refusal, suggested_decision) = classify_exec_output_inner(
        bin_name,
        &bin_digest,
        argv_owned,
        logged_env,
        exit,
        signal,
        &stdout,
        stdout_truncated,
        is_keyed_write,
        anchor_before,
    );
    Ok(ExecCapture {
        record,
        refusal,
        suggested_decision,
        stdout,
        stderr,
        elapsed_ms,
    })
}

/// Runner metadata required inside `run.start.observed.runner` (`OPEN-001` question b).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RunnerManifest {
    pub operator: String,
    pub model_family: String,
    pub odr: String,
}

/// Input arguments for appending one interior step to [`TestLog`].
#[derive(Clone, Debug)]
pub struct StepInput {
    pub ts: String,
    pub gate: Option<String>,
    pub stage: Option<String>,
    pub step: String,
    pub seed: Seed,
    pub inputs: BTreeMap<String, String>,
    pub expected: Option<(TypedValue, String)>,
    pub observed: Option<TypedValue>,
    pub cmp: String,
    pub tolerance_id: Option<String>,
    pub verdict: String,
    pub decision: String,
    pub reason: Option<String>,
    pub refusal: Option<(String, String)>,
    pub fault: Option<(String, String, u64, String)>,
    pub exec: Option<ExecRecord>,
    pub vt_ns: Option<u64>,
    pub elapsed_ms: String,
}

/// Deterministic crash-pack CAS payload required on `FAIL` / aborted `run.end` (`V-21`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CrashPack {
    pub manifest: BTreeMap<String, String>,
    pub log_prefix: Vec<String>,
    pub seeds: Vec<String>,
    pub fault_recipe: String,
    pub schedule_id: String,
    pub binary_digests: BTreeMap<String, String>,
    pub registry_digest: String,
    pub argvs: Vec<Vec<String>>,
    pub reproduce: String,
}

/// Apply the same byte limit to verified CAS reads and regular files. The
/// verified reader checks the manifest and payload without collecting them.
fn read_cas_bounded(cas: &CasStore, root: Digest) -> Result<Vec<u8>, TestlogError> {
    let mut reader = cas.open_verified(root).map_err(|e| TestlogError::Cas(e.to_string()))?;
    let size = reader.remaining_bytes();
    if size > MAX_LOG_BYTES as u64 {
        return Err(TestlogError::Cas("testlog object exceeds MAX_LOG_BYTES".into()));
    }
    let mut bytes = Vec::with_capacity(size as usize);
    reader.read_to_end(&mut bytes).map_err(|e| TestlogError::Cas(e.to_string()))?;
    if bytes.len() as u64 != size {
        return Err(TestlogError::Cas("incomplete testlog object".into()));
    }
    Ok(bytes)
}

impl CrashPack {
    fn from_records(
        records: &[Record], manifest: &BTreeMap<String, String>, schedule_id: &str, reproduce: &str,
    ) -> Self {
        let mut log_prefix = Vec::with_capacity(records.len());
        let mut seeds = Vec::new();
        let mut argvs = Vec::new();
        let mut fault_recipe = "none".to_owned();
        for r in records {
            if let Ok(line) = r.encode_line() {
                let s = String::from_utf8_lossy(line.strip_suffix(b"\n").unwrap_or(&line)).into_owned();
                log_prefix.push(s);
            }
            if let Some(sd) = r.get("seed") {
                let mut ss = String::new();
                write_value_json(&mut ss, sd);
                seeds.push(ss);
            }
            if let Some(ft) = r.get("fault")
                && *ft != Value::Null
            {
                let mut fs = String::new();
                write_value_json(&mut fs, ft);
                fault_recipe = fs;
            }
            if let Some(ex) = r.get("exec")
                && let Some(Value::Array(arr)) = ex.get("argv")
            {
                argvs.push(arr.iter().filter_map(|x| x.as_str().map(ToOwned::to_owned)).collect());
            }
        }
        let binary_digests: BTreeMap<String, String> = manifest
            .iter()
            .filter_map(|(k, v)| k.strip_prefix("bin:").map(|name| (name.to_owned(), v.clone())))
            .collect();
        let registry_digest = manifest
            .get("registry")
            .cloned()
            .unwrap_or_default();
        CrashPack {
            manifest: manifest.clone(),
            log_prefix,
            seeds,
            fault_recipe,
            schedule_id: schedule_id.to_owned(),
            binary_digests,
            registry_digest,
            argvs,
            reproduce: reproduce.to_owned(),
        }
    }

    /// Reject a valid object from another run, a prefix ending after the first
    /// failure, or metadata that disagrees with the records it purports to replay.
    fn verified_failure(
        &self, log: Option<&[&[u8]]>, replay: Option<&ValidationContext<'_>>,
    ) -> Result<Record, TestlogError> {
        let invalid = |why: &str| TestlogError::InvalidValue(format!("crash_pack {why}"));
        let mut oracle_checks = validator::OracleChecks::default();
        if let Some(ctx) = replay {
            if ctx.expected_inputs.iter().any(|(role, pin)| self.manifest.get(role) != Some(pin)) {
                return Err(invalid("manifest differs from verifier pins"));
            }
            // A crash prefix ends at the first failure. Later required steps
            // may be absent, but all candidate binaries must already be pinned.
            if ctx.expected_bin_digests.iter().any(|(name, pin)|
                self.manifest.get(&format!("bin:{name}")) != Some(pin))
            {
                return Err(invalid("binary manifest differs from verifier pins"));
            }
            let value = parse_crash_pack_json(&self.to_canonical_bytes())
                .map_err(|_| invalid("invalid replay document"))?;
            let mut failures = Vec::new();
            validator::check_pack_security(&value, 0, ctx, &mut failures);
            if !failures.is_empty() {
                return Err(invalid("failed replay content checks"));
            }
        }
        let n = self.log_prefix.len();
        if n < 2 || log.is_some_and(|lines| n >= lines.len()) {
            return Err(invalid("requires run.start through the first failing step"));
        }
        let mut records = Vec::new();
        let mut bytes = 0usize;
        for (i, line) in self.log_prefix.iter().enumerate() {
            bytes = bytes.saturating_add(line.len()).saturating_add(1);
            if bytes > MAX_LOG_BYTES || line.len() >= MAX_RECORD_BYTES {
                return Err(invalid("prefix exceeds testlog limits"));
            }
            if log.is_some_and(|lines| lines.get(i).copied() != Some(line.as_bytes())) {
                return Err(invalid("prefix differs from the cited log"));
            }
            let record = Record::decode_line(format!("{line}\n").as_bytes())
                .map_err(|_| invalid("contains a noncanonical record"))?;
            let field = |k| record.get(k).and_then(Value::as_str);
            let step = field("step");
            if (i == 0) != (step == Some("run.start")) || step == Some("run.end")
                || (i == 0 && field("verdict") != Some("PASS"))
                || (i + 1 == n) != (field("verdict") == Some("FAIL"))
                || record.get("seq") != Some(&Value::unsigned(i as u64))
                || record.get("crash_pack") != Some(&Value::Null)
                || records.first().is_some_and(|start: &Record| {
                    record.get("bead") != start.get("bead") || record.get("run_id") != start.get("run_id")
                })
            {
                return Err(invalid("prefix is not one run through its first failure"));
            }
            let Some(Value::Object(pairs)) = record.get("inputs") else {
                return Err(invalid("missing inputs"));
            };
            let inputs = pairs.iter().map(|(k, v)| {
                Ok((k.clone(), v.as_str().ok_or_else(|| invalid("invalid input"))?.to_owned()))
            }).collect::<Result<BTreeMap<_, _>, TestlogError>>()?;
            if (i == 0 && inputs != self.manifest)
                || field("inputs_digest") != Some(inputs_digest(&inputs)?.as_str())
            {
                return Err(invalid("input pins differ from the recorded inputs"));
            }
            if let Some(ctx) = replay && i > 0 && let Some(expected) = record.get("expected") {
                oracle_checks.verify(ctx, &self.manifest, &inputs, expected, true).map_err(invalid)?;
            }
            if let Some(exec) = record.get("exec").filter(|v| **v != Value::Null) {
                let name = exec.get("bin").and_then(Value::as_str).ok_or_else(|| invalid("missing binary"))?;
                let pin = self.binary_digests.get(name).ok_or_else(|| invalid("missing binary pin"))?;
                if exec.get("bin_digest").and_then(Value::as_str) != Some(pin.as_str())
                    || replay.and_then(|ctx| ctx.expected_bin_digests.get(name)).is_some_and(|p| p != pin)
                {
                    return Err(invalid("binary digest differs from the recorded execution"));
                }
            }
            records.push(record);
        }
        if self.schedule_id.trim().is_empty() || self.reproduce.trim().is_empty()
            || self.registry_digest.is_empty()
            || *self != Self::from_records(&records, &self.manifest, &self.schedule_id, &self.reproduce)
        {
            return Err(invalid("metadata differs from its failing prefix"));
        }
        records.pop().ok_or_else(|| invalid("empty prefix"))
    }

    /// Encode to deterministic compact UTF-8 JSON bytes with sorted keys.
    #[must_use]
    pub fn to_canonical_bytes(&self) -> Vec<u8> {
        let map_obj = |m: &BTreeMap<String, String>| {
            Value::Object(m.iter().map(|(k, v)| (k.clone(), Value::string(v))).collect())
        };
        let root = Value::Object(vec![
            (
                "argvs".into(),
                Value::Array(
                    self.argvs
                        .iter()
                        .map(|a| Value::Array(a.iter().map(Value::string).collect()))
                        .collect(),
                ),
            ),
            ("binary_digests".into(), map_obj(&self.binary_digests)),
            ("fault_recipe".into(), Value::string(&self.fault_recipe)),
            ("log_prefix".into(), Value::Array(self.log_prefix.iter().map(Value::string).collect())),
            ("manifest".into(), map_obj(&self.manifest)),
            ("registry_digest".into(), Value::string(&self.registry_digest)),
            ("reproduce".into(), Value::string(&self.reproduce)),
            ("schedule_id".into(), Value::string(&self.schedule_id)),
            ("seeds".into(), Value::Array(self.seeds.iter().map(Value::string).collect())),
        ]);
        let mut s = String::new();
        write_value_json(&mut s, &root);
        s.into_bytes()
    }

    /// Parse and validate that all 9 required crash-pack members are present and well-typed.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, TestlogError> {
        let val = parse_crash_pack_json(bytes).map_err(|e| TestlogError::Codec(e.to_string()))?;
        let Value::Object(ref entries) = val else {
            return Err(TestlogError::InvalidValue("crash_pack must be a JSON object".into()));
        };
        for req in CRASH_PACK_KEYS {
            if !entries.iter().any(|(k, _)| k == req) {
                return Err(TestlogError::InvalidValue(format!(
                    "crash_pack missing required member `{req}`"
                )));
            }
        }
        let str_map = |k: &str| -> Result<BTreeMap<String, String>, TestlogError> {
            let Some(Value::Object(m)) = val.get(k) else {
                return Err(TestlogError::InvalidValue(format!("crash_pack.{k} must be object")));
            };
            let mut out = BTreeMap::new();
            for (mk, mv) in m {
                let Some(s) = mv.as_str() else {
                    return Err(TestlogError::InvalidValue(format!("crash_pack.{k}.{mk} must be string")));
                };
                out.insert(mk.clone(), s.to_owned());
            }
            Ok(out)
        };
        let str_vec = |k: &str| -> Result<Vec<String>, TestlogError> {
            let Some(Value::Array(arr)) = val.get(k) else {
                return Err(TestlogError::InvalidValue(format!("crash_pack.{k} must be array")));
            };
            arr.iter()
                .map(|x| x.as_str().map(ToOwned::to_owned).ok_or_else(|| TestlogError::InvalidValue(format!("crash_pack.{k} entry must be string"))))
                .collect()
        };
        let req_s = |k: &str| -> Result<String, TestlogError> {
            val.get(k)
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
                .ok_or_else(|| TestlogError::InvalidValue(format!("crash_pack.{k} must be string")))
        };
        let Some(Value::Array(raw_argvs)) = val.get("argvs") else {
            return Err(TestlogError::InvalidValue("crash_pack.argvs must be array".into()));
        };
        let mut argvs = Vec::with_capacity(raw_argvs.len());
        for row in raw_argvs {
            let Value::Array(items) = row else {
                return Err(TestlogError::InvalidValue("crash_pack.argvs item must be array".into()));
            };
            let mut line = Vec::with_capacity(items.len());
            for it in items {
                let s = it.as_str().ok_or_else(|| TestlogError::InvalidValue("crash_pack argv must be string".into()))?;
                line.push(s.to_owned());
            }
            argvs.push(line);
        }
        let log_prefix = str_vec("log_prefix")?;
        if log_prefix.is_empty() {
            return Err(TestlogError::InvalidValue("crash_pack.log_prefix must be non-empty".into()));
        }
        for (i, line) in log_prefix.iter().enumerate() {
            let parsed = parse_source_json(line.as_bytes()).map_err(|e| {
                TestlogError::InvalidValue(format!("crash_pack.log_prefix[{i}] invalid JSON: {e}"))
            })?;
            if i == 0 && ["bead", "run_id"].iter().any(|key| {
                val.get(key).is_some_and(|pin| Some(pin) != parsed.get(key))
            }) {
                return Err(TestlogError::InvalidValue("crash_pack identity differs from run.start".into()));
            }
            if !matches!(parsed, Value::Object(_)) {
                return Err(TestlogError::InvalidValue(format!(
                    "crash_pack.log_prefix[{i}] must be JSON object"
                )));
            }
        }
        let manifest = str_map("manifest")?;
        if manifest.is_empty() {
            return Err(TestlogError::InvalidValue("crash_pack.manifest must be non-empty".into()));
        }
        let fault_recipe = req_s("fault_recipe")?;
        if fault_recipe.trim().is_empty() {
            return Err(TestlogError::InvalidValue("crash_pack.fault_recipe must be non-empty".into()));
        }
        let schedule_id = req_s("schedule_id")?;
        if schedule_id.trim().is_empty() {
            return Err(TestlogError::InvalidValue("crash_pack.schedule_id must be non-empty".into()));
        }
        let registry_digest = req_s("registry_digest")?;
        if registry_digest.trim().is_empty() {
            return Err(TestlogError::InvalidValue("crash_pack.registry_digest must be non-empty".into()));
        }
        let reproduce = req_s("reproduce")?;
        if reproduce.trim().is_empty() {
            return Err(TestlogError::InvalidValue("crash_pack.reproduce must be non-empty".into()));
        }
        Ok(Self {
            manifest,
            log_prefix,
            seeds: str_vec("seeds")?,
            fault_recipe,
            schedule_id,
            binary_digests: str_map("binary_digests")?,
            registry_digest,
            argvs,
            reproduce,
        })
    }

    /// Persist this crash pack into `FMT-CAS-1` and return `"blake3:<64hex>"`.
    pub fn store_in_cas(&self, cas: &mut CasStore) -> Result<String, TestlogError> {
        let bytes = self.to_canonical_bytes();
        let (manifest, _) = cas
            .put_bytes(&bytes)
            .map_err(|e| TestlogError::Cas(e.to_string()))?;
        Ok(format!("blake3:{}", manifest.root.to_hex()))
    }

    /// Load, verify, and return both parsed `CrashPack` and verified raw bytes from `FMT-CAS-1`.
    pub(crate) fn load_from_cas_bytes(
        cas: &CasStore,
        digest_str: &str,
    ) -> Result<(Self, Vec<u8>), TestlogError> {
        let hex = digest_str
            .strip_prefix("blake3:")
            .ok_or_else(|| TestlogError::InvalidValue("crash_pack digest must start with blake3:".into()))?;
        let dig = Digest::parse_hex(hex).map_err(|e| TestlogError::InvalidValue(e.to_string()))?;
        let bytes = read_cas_bounded(cas, dig)?;
        let pack = Self::from_bytes(&bytes)?;
        Ok((pack, bytes))
    }

    /// Load and verify a crash pack from `FMT-CAS-1`.
    pub fn load_from_cas(cas: &CasStore, digest_str: &str) -> Result<Self, TestlogError> {
        Self::load_from_cas_bytes(cas, digest_str).map(|(p, _)| p)
    }
}

/// Result of replaying a failing record captured inside a [`CrashPack`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReplayResult {
    pub step: String,
    pub expected_verdict: String,
    pub reproduced_outcome: String,
    pub reproduced_refusal: Option<(String, String)>,
    /// True when the record carried no `exec` block and only canonical roundtrip was verified.
    pub canonical_only: bool,
    pub matched: bool,
}

/// Replay the failing record in a [`CrashPack`], running the recorded binary via `bin_paths`
/// when the failing record has an `exec` block, or verifying its recorded deterministic record.
pub fn replay_crash_pack(
    pack: &CrashPack,
    bin_paths: &BTreeMap<String, std::path::PathBuf>,
) -> Result<ReplayResult, TestlogError> {
    replay_with_context(pack, bin_paths, &ValidationContext::default())
}

fn replay_with_context(
    pack: &CrashPack,
    bin_paths: &BTreeMap<String, std::path::PathBuf>,
    ctx: &ValidationContext<'_>,
) -> Result<ReplayResult, TestlogError> {
    let failure = pack.verified_failure(None, Some(ctx))?;
    let rec = failure.as_value();
    let step = rec.get("step").and_then(Value::as_str).unwrap_or("unknown").to_owned();
    let expected_verdict = rec.get("verdict").and_then(Value::as_str).unwrap_or("FAIL").to_owned();
    let orig_ref = rec.get("refusal").and_then(|rv| match rv {
        Value::Object(_) => Some((
            rv.get("code")?.as_str()?.to_owned(),
            rv.get("title")?.as_str()?.to_owned(),
        )),
        _ => None,
    });
    if let Some(ex) = rec.get("exec")
        && *ex != Value::Null
    {
        let bin = ex.get("bin").and_then(Value::as_str).ok_or_else(|| TestlogError::Replay("missing exec.bin".into()))?;
        let exp_dig = ex.get("bin_digest").and_then(Value::as_str).unwrap_or("");
        let exp_outcome = ex.get("outcome").and_then(Value::as_str).unwrap_or("");
        let bin_path = bin_paths
            .get(bin)
            .ok_or_else(|| TestlogError::Replay(format!("no executable path supplied for `{bin}`")))?;
        let actual_dig = hash_binary_file(bin_path)?;
        if actual_dig != exp_dig {
            return Err(TestlogError::Replay(format!(
                "binary digest drift for `{bin}`: expected {exp_dig}, got {actual_dig}"
            )));
        }
        let exp_exit = match ex.get("exit") {
            Some(Value::Number(n)) => Some(n.parse::<u64>().map_err(|_| TestlogError::Replay("invalid exec.exit".into()))?),
            Some(Value::Null) | None => None,
            _ => return Err(TestlogError::Replay("exec.exit must be integer or null".into())),
        };
        let exp_signal = match ex.get("signal") {
            Some(Value::Number(n)) => Some(n.parse::<u64>().map_err(|_| TestlogError::Replay("invalid exec.signal".into()))?),
            Some(Value::Null) | None => None,
            _ => return Err(TestlogError::Replay("exec.signal must be integer or null".into())),
        };
        let exp_env_dig = match ex.get("envelope_digest") {
            Some(Value::String(s)) => Some(s.as_str()),
            Some(Value::Null) | None => None,
            _ => return Err(TestlogError::Replay("exec.envelope_digest must be string or null".into())),
        };
        let exp_env_ev = match ex.get("envelope_event") {
            Some(Value::String(s)) => Some(s.as_str()),
            Some(Value::Null) | None => None,
            _ => return Err(TestlogError::Replay("exec.envelope_event must be string or null".into())),
        };
        let exp_anchor_before = match ex.get("anchor_before") {
            Some(Value::String(s)) => Some(s.to_owned()),
            Some(Value::Null) | None => None,
            _ => return Err(TestlogError::Replay("exec.anchor_before must be string or null".into())),
        };
        let exp_anchor_after = match ex.get("anchor_after") {
            Some(Value::String(s)) => Some(s.as_str()),
            Some(Value::Null) | None => None,
            _ => return Err(TestlogError::Replay("exec.anchor_after must be string or null".into())),
        };
        let mut exp_certs: Vec<String> = Vec::new();
        match ex.get("certs") {
            Some(Value::Array(arr)) => {
                for item in arr {
                    let s = item.as_str().ok_or_else(|| TestlogError::Replay("non-string entry in exec.certs".into()))?;
                    exp_certs.push(s.to_owned());
                }
            }
            None => {}
            _ => return Err(TestlogError::Replay("exec.certs must be array".into())),
        }
        let mut argv_vec: Vec<String> = Vec::new();
        match ex.get("argv") {
            Some(Value::Array(arr)) => {
                for item in arr {
                    let s = item.as_str().ok_or_else(|| TestlogError::Replay("non-string entry in exec.argv".into()))?;
                    argv_vec.push(s.to_owned());
                }
            }
            None => {}
            _ => return Err(TestlogError::Replay("exec.argv must be array".into())),
        }
        let argv_refs: Vec<&str> = argv_vec.iter().map(String::as_str).collect();
        let mut env_map = BTreeMap::new();
        match ex.get("env") {
            Some(Value::Object(em)) => {
                for (k, v) in em {
                    let sv = v.as_str().ok_or_else(|| TestlogError::Replay(format!("non-string exec.env.{k}")))?;
                    env_map.insert(k.clone(), sv.to_owned());
                }
            }
            None => {}
            _ => return Err(TestlogError::Replay("exec.env must be object".into())),
        }
        let is_kw = exp_outcome == "indeterminate_write";
        let cap = run_binary(bin, bin_path, &argv_refs, &env_map, is_kw, exp_anchor_before, None)?;
        let matched = cap.record.outcome.as_str() == exp_outcome
            && cap.record.exit == exp_exit
            && cap.record.signal == exp_signal
            && cap.record.envelope_digest.as_deref() == exp_env_dig
            && cap.record.envelope_event.as_deref() == exp_env_ev
            && cap.record.anchor_after.as_deref() == exp_anchor_after
            && cap.record.certs == exp_certs
            && cap.refusal == orig_ref;
        return Ok(ReplayResult {
            step,
            expected_verdict,
            reproduced_outcome: cap.record.outcome.as_str().to_owned(),
            reproduced_refusal: cap.refusal,
            canonical_only: false,
            matched,
        });
    }
    // Non-exec failing record: no binary to re-execute; verify canonical decode & exact bytes stability.
    let reencoded = failure.encode_line().map_err(|e| TestlogError::Replay(e.to_string()))?;
    Ok(ReplayResult {
        step,
        expected_verdict,
        reproduced_outcome: "canonical_roundtrip_only".to_owned(),
        reproduced_refusal: orig_ref,
        canonical_only: true,
        matched: pack.log_prefix.last().is_some_and(|s| reencoded.strip_suffix(b"\n") == Some(s.as_bytes())),
    })
}

/// Receipt returned by [`TestLog::finish`] after validation and `FMT-CAS-1` persistence.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LogReceipt {
    /// `FMT-CAS-1` Merkle root digest (`blake3:<64hex>`) of the stored NDJSON log.
    pub log_digest: String,
    /// Flat BLAKE3 digest (`blake3:<64hex>`) over the exact raw NDJSON disk bytes.
    pub raw_log_digest: String,
    pub trace_digest: String,
    pub validator_report_digest: String,
    pub crash_pack: Option<String>,
}

/// Validate an existing NDJSON stream before admitting it to the log CAS.
/// Failed runs must already have a verifiable crash pack in this store.
/// Invalid logs return their exact diagnostics without appending either object.
pub fn append_validated_log(
    bytes: &[u8], cas: &mut CasStore, ctx: &ValidationContext<'_>,
) -> Result<LogReceipt, TestlogError> {
    let report = validator::validate_stream(bytes, &ctx.clone_with_cas(Some(cas)), ValidationMode::Citation);
    store_validated_log(bytes, cas, report)
}

fn end_crash_pack(bytes: &[u8]) -> Result<Option<String>, TestlogError> {
    let end = bytes.split_inclusive(|b| *b == b'\n').next_back()
        .ok_or_else(|| TestlogError::InvalidValue("missing run.end".into()))?;
    let record = Record::decode_line(end).map_err(|e| TestlogError::Codec(e.to_string()))?;
    Ok(record.get("crash_pack").and_then(Value::as_str).map(str::to_owned))
}

fn store_validated_log(
    bytes: &[u8], cas: &mut CasStore, report: ValidationReport,
) -> Result<LogReceipt, TestlogError> {
    if !report.valid {
        return Err(TestlogError::ValidationFailed(Box::new(report)));
    }
    let trace_digest = report.trace_digest.clone()
        .ok_or_else(|| TestlogError::Codec("validated log lacks a trace digest".into()))?;
    let crash_pack = end_crash_pack(bytes)?;
    let (manifest, _) = cas.put_bytes(bytes).map_err(|e| TestlogError::Cas(e.to_string()))?;
    let log_digest = format!("blake3:{}", manifest.root.to_hex());
    if log_digest != report.cas_root {
        return Err(TestlogError::Cas("stored log root differs from validation".into()));
    }
    let (stored_report, _) = cas.put_bytes(report.to_ndjson_line().as_bytes())
        .map_err(|e| TestlogError::Cas(e.to_string()))?;
    Ok(LogReceipt {
        log_digest,
        raw_log_digest: report.log_digest,
        trace_digest,
        validator_report_digest: format!("blake3:{}", stored_report.root.to_hex()),
        crash_pack,
    })
}

impl LogReceipt {
    /// Revalidate the entire citation before supplying the registry's gate
    /// evaluator with its CAS root and trace. A valid log can record a FAIL.
    /// The gate's outcome and denominator are independent checks.
    pub fn verify_for_gate(
        &self, cas: &CasStore, ctx: &ValidationContext<'_>,
    ) -> Result<fpline_registry::gate_eval::LogValidationState, TestlogError> {
        self.restore_verified(cas, ctx)?;
        let digest = |pin: &str| pin.strip_prefix("blake3:").and_then(|hex| Digest::parse_hex(hex).ok())
            .ok_or_else(|| TestlogError::InvalidValue("invalid gate receipt digest".into()));
        Ok(fpline_registry::gate_eval::LogValidationState::Valid {
            log_digest: digest(&self.log_digest)?,
            trace_digest: digest(&self.trace_digest)?,
        })
    }
    /// Restore a cited run from the supplied CAS and revalidate it against
    /// the caller's independent evidence. No receipt field supplies its own proof.
    pub fn restore_verified(
        &self, cas: &CasStore, ctx: &ValidationContext<'_>,
    ) -> Result<Vec<u8>, TestlogError> {
        let read = |reference: &str| {
            let root = reference.strip_prefix("blake3:")
                .and_then(|hex| Digest::parse_hex(hex).ok())
                .ok_or_else(|| TestlogError::InvalidValue("invalid receipt CAS reference".into()))?;
            read_cas_bounded(cas, root)
        };
        let bytes = read(&self.log_digest)?;
        let report = validator::validate_stream(&bytes, &ctx.clone_with_cas(Some(cas)), ValidationMode::Citation);
        if !report.valid {
            return Err(TestlogError::ValidationFailed(Box::new(report)));
        }
        if report.cas_root != self.log_digest || report.log_digest != self.raw_log_digest
            || report.trace_digest.as_ref() != Some(&self.trace_digest)
        {
            return Err(TestlogError::Cas("receipt log root, raw or trace digest mismatch".into()));
        }
        if end_crash_pack(&bytes)? != self.crash_pack {
            return Err(TestlogError::Cas("receipt crash pack differs from run.end".into()));
        }
        if read(&self.validator_report_digest)? != report.to_ndjson_line().as_bytes() {
            return Err(TestlogError::Cas("stored validator report differs from revalidation".into()));
        }
        Ok(bytes)
    }
}

/// First deterministic divergence returned by [`first_divergence`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Divergence {
    pub seq: u64,
    pub key: String,
    pub left: String,
    pub right: String,
}

fn strip_for_trace(val: &Value, is_run_start: bool) -> Value {
    let Value::Object(entries) = val else {
        return val.clone();
    };
    let mut out = Vec::with_capacity(entries.len());
    for (k, v) in entries {
        if matches!(k.as_str(), "ts" | "run_id" | "elapsed_ms" | "crash_pack") {
            continue;
        }
        if is_run_start && k == "observed" && let Value::Object(obs_entries) = v {
            let mut stripped_obs = Vec::with_capacity(obs_entries.len());
            for (ok, ov) in obs_entries {
                if ok == "v" && let Value::Object(map_entries) = ov {
                    let filtered: Vec<(String, Value)> = map_entries
                        .iter()
                        .filter(|(mk, _)| !matches!(mk.as_str(), "host" | "runner"))
                        .cloned()
                        .collect();
                    stripped_obs.push((ok.clone(), Value::Object(filtered)));
                } else {
                    stripped_obs.push((ok.clone(), ov.clone()));
                }
            }
            out.push((k.clone(), Value::Object(stripped_obs)));
        } else {
            out.push((k.clone(), v.clone()));
        }
    }
    Value::Object(out)
}

/// Compute canonical `trace_digest` over validated [`Record`]s (strips `ts`, `run_id`,
/// `elapsed_ms`, `crash_pack`, `run.start.observed.host`, `run.start.observed.runner`; keeps `vt_ns`).
#[must_use]
pub fn trace_digest_records(records: &[Record]) -> Digest {
    let mut joined = String::new();
    for rec in records {
        let is_start = rec.get("step").and_then(Value::as_str) == Some("run.start");
        let stripped = strip_for_trace(rec.as_value(), is_start);
        write_value_json(&mut joined, &stripped);
        joined.push('\n');
    }
    hash(joined.as_bytes())
}

/// Compute canonical `trace_digest` from raw NDJSON log bytes.
pub fn trace_digest_bytes(log_bytes: &[u8]) -> Result<Digest, TestlogError> {
    let records = decode(log_bytes).map_err(|e| TestlogError::Codec(e.to_string()))?;
    Ok(trace_digest_records(&records))
}

/// Compare two raw canonical logs on trace identity and return the first `(seq, key)` divergence.
pub fn first_divergence(a: &[u8], b: &[u8]) -> Result<Option<Divergence>, TestlogError> {
    let ra = decode(a).map_err(|e| TestlogError::Codec(e.to_string()))?;
    let rb = decode(b).map_err(|e| TestlogError::Codec(e.to_string()))?;
    let shared = ra.len().min(rb.len());
    for i in 0..shared {
        let is_start_a = ra[i].get("step").and_then(Value::as_str) == Some("run.start");
        let is_start_b = rb[i].get("step").and_then(Value::as_str) == Some("run.start");
        let sa = strip_for_trace(ra[i].as_value(), is_start_a);
        let sb = strip_for_trace(rb[i].as_value(), is_start_b);
        if sa != sb {
            for k in KEYS {
                if matches!(k, "ts" | "run_id" | "elapsed_ms" | "crash_pack") {
                    continue;
                }
                let va = sa.get(k);
                let vb = sb.get(k);
                if va != vb {
                    let (mut ls, mut rs) = (String::new(), String::new());
                    if let Some(x) = va {
                        write_value_json(&mut ls, x);
                    }
                    if let Some(x) = vb {
                        write_value_json(&mut rs, x);
                    }
                    return Ok(Some(Divergence {
                        seq: i as u64,
                        key: k.to_owned(),
                        left: ls,
                        right: rs,
                    }));
                }
            }
        }
    }
    if ra.len() != rb.len() {
        return Ok(Some(Divergence {
            seq: shared as u64,
            key: "<length>".to_owned(),
            left: ra.len().to_string(),
            right: rb.len().to_string(),
        }));
    }
    Ok(None)
}

/// Stateful canonical `fpline.testlog/1` log builder writing directly through `fpline-formats`.
#[derive(Clone, Debug)]
pub struct TestLog {
    run_id: String,
    bead: String,
    base_inputs: BTreeMap<String, String>,
    records: Vec<Record>,
    vt_mode: bool,
    last_vt_ns: Option<u64>,
    started_at: Instant,
}

impl TestLog {
    /// Begin a new log with `seq = 0` (`run.start` manifest).
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        ts: &str,
        run_id: impl Into<String>,
        bead: impl Into<String>,
        base_inputs: BTreeMap<String, String>,
        host: &str,
        determinism_lane: &str,
        build_profile: &str,
        harness_digest: &str,
        runner: &RunnerManifest,
        vt_ns: Option<u64>,
    ) -> Result<Self, TestlogError> {
        let run_id = run_id.into();
        let bead = bead.into();
        let runner_map = TypedValue::Map(BTreeMap::from([
            ("model_family".into(), TypedValue::Str(runner.model_family.clone())),
            ("odr".into(), TypedValue::Str(runner.odr.clone())),
            ("operator".into(), TypedValue::Str(runner.operator.clone())),
        ]));
        let obs = TypedValue::Map(BTreeMap::from([
            ("build_profile".into(), TypedValue::Str(build_profile.to_owned())),
            ("determinism_lane".into(), TypedValue::Str(determinism_lane.to_owned())),
            ("harness".into(), TypedValue::Digest(harness_digest.to_owned())),
            ("host".into(), TypedValue::Str(host.to_owned())),
            ("runner".into(), runner_map),
        ]));
        let rec = build_record(
            ts,
            &run_id,
            0,
            &bead,
            None,
            None,
            "run.start",
            &Seed::None,
            &base_inputs,
            None,
            Some(&obs),
            "none",
            None,
            "PASS",
            "none",
            None,
            None,
            None,
            None,
            vt_ns,
            "0",
            None,
        )?;
        Ok(Self {
            run_id,
            bead,
            base_inputs,
            records: vec![rec],
            vt_mode: vt_ns.is_some(),
            last_vt_ns: vt_ns,
            started_at: Instant::now(),
        })
    }

    /// Append one interior step record with automatic contiguous `seq` numbering.
    pub fn push_step(&mut self, s: StepInput) -> Result<u64, TestlogError> {
        let seq = self.records.len() as u64;
        let exp_ref = s.expected.as_ref().map(|(v, src)| (v, src.as_str()));
        let rec = build_record(
            &s.ts,
            &self.run_id,
            seq,
            &self.bead,
            s.gate.as_deref(),
            s.stage.as_deref(),
            &s.step,
            &s.seed,
            &s.inputs,
            exp_ref,
            s.observed.as_ref(),
            &s.cmp,
            s.tolerance_id.as_deref(),
            &s.verdict,
            &s.decision,
            s.reason.as_deref(),
            s.refusal.as_ref().map(|(c, t)| (c.as_str(), t.as_str())),
            s.fault.as_ref().map(|(c, l, tr, ct)| (c.as_str(), l.as_str(), *tr, ct.as_str())),
            s.exec.as_ref(),
            s.vt_ns,
            &s.elapsed_ms,
            None,
        )?;
        if let Some(vt) = s.vt_ns {
            self.last_vt_ns = Some(vt);
        }
        self.records.push(rec);
        Ok(seq)
    }

    /// Build a default [`CrashPack`] covering the prefix through the first failing record.
    #[must_use]
    pub fn build_crash_pack(&self, schedule_id: &str, reproduce: &str) -> CrashPack {
        let fail_idx = self
            .records
            .iter()
            .position(|r| r.get("verdict").and_then(Value::as_str) == Some("FAIL"))
            .unwrap_or_else(|| self.records.len().saturating_sub(1));
        let prefix = self.records.split_at(fail_idx + 1).0;
        CrashPack::from_records(prefix, &self.base_inputs, schedule_id, reproduce)
    }

    /// Append `run.end`, store a [`CrashPack`] in CAS if any step failed, validate against
    /// `V-01..V-22`, store the canonical NDJSON bytes in `cas` (`FMT-CAS-1`), and return [`LogReceipt`].
    pub fn finish(
        mut self,
        end_ts: &str,
        elapsed_ms_override: Option<&str>,
        not_run_reason: Option<&str>,
        reproduce_cmd: &str,
        cas: &mut CasStore,
        ctx: &ValidationContext<'_>,
    ) -> Result<(Vec<u8>, LogReceipt), TestlogError> {
        let mut pass = 0u64;
        let mut fail = 0u64;
        let mut not_run = 0u64;
        for r in self.records.iter().skip(1) {
            match r.get("verdict").and_then(Value::as_str) {
                Some("PASS") => pass += 1,
                Some("FAIL") => fail += 1,
                Some("NOT-RUN") => not_run += 1,
                _ => fail += 1,
            }
        }
        let n = pass + fail + not_run;
        let (verdict, reason) = if fail > 0 {
            ("FAIL", Some("one_or_more_steps_failed"))
        } else if not_run > 0 {
            ("NOT-RUN", not_run_reason.or(Some("step_not_run")))
        } else {
            ("PASS", None)
        };
        let pending_pack = if verdict == "FAIL" {
            let pack = self.build_crash_pack("default", reproduce_cmd);
            let pack_bytes = pack.to_canonical_bytes();
            let expected_root = fpline_object::build_merkle_layout(&pack_bytes).root;
            Some((pack, pack_bytes, format!("blake3:{}", expected_root.to_hex())))
        } else {
            None
        };
        let crash_pack = pending_pack.as_ref().map(|(_, _, d)| d.clone());
        let end_elapsed = elapsed_ms_override
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format_elapsed_ms(self.started_at.elapsed()));
        let counts = TypedValue::Counts { n, pass, fail, not_run };
        let end_rec = build_record(
            end_ts,
            &self.run_id,
            self.records.len() as u64,
            &self.bead,
            None,
            None,
            "run.end",
            &Seed::None,
            &self.base_inputs,
            None,
            Some(&counts),
            "none",
            None,
            verdict,
            "none",
            reason,
            None,
            None,
            None,
            if self.vt_mode { self.last_vt_ns } else { None },
            &end_elapsed,
            crash_pack.as_deref(),
        )?;
        self.records.push(end_rec);
        let bytes = encode(&self.records).map_err(|e| TestlogError::Codec(e.to_string()))?;
        // Validate BEFORE writing crash pack or log into CAS so a secret/canary failure (V-14..V-16)
        // never persists unredacted bytes into content-addressed storage.
        let mut pre_ctx = ctx.clone_with_cas(None);
        pre_ctx.cas = None;
        let pre_report = validator::validate_stream(&bytes, &pre_ctx, ValidationMode::Writer);
        if !pre_report.valid {
            return Err(TestlogError::ValidationFailed(Box::new(pre_report)));
        }
        if let Some((pack, pack_bytes, expected_dig)) = pending_pack {
            pack.verified_failure(None, None)?;
            let pack_val = parse_crash_pack_json(&pack_bytes)
                .map_err(|e| TestlogError::Codec(e.to_string()))?;
            let mut pack_failures = Vec::new();
            validator::check_pack_security(&pack_val, self.records.len().saturating_sub(1) as u64, &pre_ctx, &mut pack_failures);
            if !pack_failures.is_empty() {
                return Err(TestlogError::ValidationFailed(Box::new(ValidationReport {
                    log_digest: pre_report.log_digest,
                    cas_root: pre_report.cas_root,
                    trace_digest: None,
                    valid: false,
                    counts: pre_report.counts,
                    failures: pack_failures,
                })));
            }
            let stored_dig = pack.store_in_cas(cas)?;
            if stored_dig != expected_dig {
                return Err(TestlogError::Cas(format!(
                    "crash-pack CAS root mismatch: expected {expected_dig}, stored {stored_dig}"
                )));
            }
        }
        let check_ctx = ctx.clone_with_cas(Some(cas));
        let report = validator::validate_stream(&bytes, &check_ctx, ValidationMode::Writer);
        let receipt = store_validated_log(&bytes, cas, report)?;
        Ok((bytes, receipt))
    }
}

/// Build and roundtrip-check one canonical `fpline.testlog/1` [`Record`].
#[allow(clippy::too_many_arguments)]
pub fn build_record(
    ts: &str,
    run_id: &str,
    seq: u64,
    bead: &str,
    gate: Option<&str>,
    stage: Option<&str>,
    step: &str,
    seed: &Seed,
    inputs: &BTreeMap<String, String>,
    expected: Option<(&TypedValue, &str)>,
    observed: Option<&TypedValue>,
    cmp: &str,
    tolerance_id: Option<&str>,
    verdict: &str,
    decision: &str,
    reason: Option<&str>,
    refusal: Option<(&str, &str)>,
    fault: Option<(&str, &str, u64, &str)>,
    exec: Option<&ExecRecord>,
    vt_ns: Option<u64>,
    elapsed_ms: &str,
    crash_pack: Option<&str>,
) -> Result<Record, TestlogError> {
    let idig = inputs_digest(inputs)?;
    let inputs_val = Value::Object(inputs.iter().map(|(k, v)| (k.clone(), Value::string(v))).collect());
    let expected_val = expected.map_or(Value::Null, |(tv, src)| tv.to_expected_value(src));
    let observed_val = observed.map_or(Value::Null, TypedValue::to_value);
    let refusal_val = refusal.map_or(Value::Null, |(c, t)| {
        Value::Object(vec![("code".into(), Value::string(c)), ("title".into(), Value::string(t))])
    });
    let fault_val = fault.map_or(Value::Null, |(cl, lib, tr, ctrl)| {
        Value::Object(vec![
            ("class".into(), Value::string(cl)),
            ("library".into(), Value::string(lib)),
            ("trial".into(), Value::unsigned(tr)),
            ("control".into(), Value::string(ctrl)),
        ])
    });
    let fields = BTreeMap::from([
        ("schema".into(), Value::string(SCHEMA)),
        ("ts".into(), Value::string(ts)),
        ("run_id".into(), Value::string(run_id)),
        ("seq".into(), Value::unsigned(seq)),
        ("bead".into(), Value::string(bead)),
        ("gate".into(), gate.map_or(Value::Null, Value::string)),
        ("stage".into(), stage.map_or(Value::Null, Value::string)),
        ("step".into(), Value::string(step)),
        ("seed".into(), seed.to_value()),
        ("inputs".into(), inputs_val),
        ("inputs_digest".into(), Value::string(idig)),
        ("expected".into(), expected_val),
        ("observed".into(), observed_val),
        ("cmp".into(), Value::string(cmp)),
        ("tolerance_id".into(), tolerance_id.map_or(Value::Null, Value::string)),
        ("verdict".into(), Value::string(verdict)),
        ("decision".into(), Value::string(decision)),
        ("reason".into(), reason.map_or(Value::Null, Value::string)),
        ("refusal".into(), refusal_val),
        ("fault".into(), fault_val),
        ("exec".into(), exec.map_or(Value::Null, ExecRecord::to_value)),
        ("vt_ns".into(), vt_ns.map_or(Value::Null, |v| Value::string(v.to_string()))),
        ("elapsed_ms".into(), Value::Number(elapsed_ms.to_owned())),
        ("crash_pack".into(), crash_pack.map_or(Value::Null, Value::string)),
    ]);
    let rec = Record::from_fields(fields).map_err(|e| TestlogError::Codec(e.to_string()))?;
    let line = rec.encode_line().map_err(|e| TestlogError::Codec(e.to_string()))?;
    if line.len() > MAX_RECORD_BYTES {
        return Err(TestlogError::Codec("record exceeds MAX_RECORD_BYTES".into()));
    }
    Record::decode_line(&line).map_err(|e| TestlogError::Codec(e.to_string()))
}

fn load_log_arg(arg: &str, cas: Option<&CasStore>) -> Result<Vec<u8>, TestlogError> {
    if let Some(hex) = arg.strip_prefix("blake3:") {
        let store = cas.ok_or_else(|| {
            TestlogError::Cas("CAS store required to resolve blake3: log reference".into())
        })?;
        let dig = Digest::parse_hex(hex).map_err(|e| TestlogError::InvalidValue(e.to_string()))?;
        return read_cas_bounded(store, dig);
    }
    read_regular_bounded_opt(Path::new(arg), MAX_LOG_BYTES)
        .map_err(|e| TestlogError::Io(e.to_string()))?
        .ok_or_else(|| TestlogError::Io(format!("log file not found: {arg}")))
}

/// Dev-only `testlog` tool dispatcher (`validate`, `digest`, `diff`, `schema`, `replay`).
/// Emits canonical NDJSON/JSON and returns exit `0` when valid/equal, `8` when invalid/divergent, `2` on usage error.
pub fn cli_dispatch(
    args: &[String],
    cas: Option<&CasStore>,
    bin_paths: &BTreeMap<String, std::path::PathBuf>,
    ctx: &ValidationContext<'_>,
) -> (u8, String) {
    let cas = cas.or(ctx.cas);
    let Some(sub) = args.first().map(String::as_str) else {
        return (2, "{\"error\":\"usage: testlog <validate|digest|diff|schema|replay> ...\"}\n".into());
    };
    match sub {
        "schema" if args.len() == 1 => (0, testlog_json_schema()),
        "validate" if args.len() == 2 => match load_log_arg(&args[1], cas) {
            Ok(bytes) => {
                let vctx = ctx.clone_with_cas(cas);
                let rep = validator::validate_stream(&bytes, &vctx, ValidationMode::Citation);
                let rc = rep.exit_code();
                (rc, rep.to_ndjson_line())
            }
            Err(e) => {
                let mut msg = String::new();
                push_json_str(&mut msg, &e.to_string());
                (ExitCode::Verification as u8, format!("{{\"valid\":false,\"error\":{msg}}}\n"))
            }
        },
        "digest" if args.len() == 2 => match load_log_arg(&args[1], cas) {
            Ok(bytes) => match trace_digest_bytes(&bytes) {
                Ok(td) => {
                    let ld = hash(&bytes).to_hex();
                    let cas_root = fpline_object::build_merkle_layout(&bytes).root.to_hex();
                    (0, format!("{{\"log_digest\":\"blake3:{ld}\",\"cas_root\":\"blake3:{cas_root}\",\"trace_digest\":\"blake3:{}\"}}\n", td.to_hex()))
                }
                Err(e) => {
                    let mut msg = String::new();
                    push_json_str(&mut msg, &e.to_string());
                    (ExitCode::Verification as u8, format!("{{\"error\":{msg}}}\n"))
                }
            },
            Err(e) => {
                let mut msg = String::new();
                push_json_str(&mut msg, &e.to_string());
                (ExitCode::Verification as u8, format!("{{\"error\":{msg}}}\n"))
            }
        },
        "diff" if args.len() == 3 => {
            let a = match load_log_arg(&args[1], cas) {
                Ok(bytes) => bytes,
                Err(e) => {
                    let mut msg = String::new();
                    push_json_str(&mut msg, &format!("left log: {e}"));
                    return (ExitCode::Verification as u8, format!("{{\"error\":{msg}}}\n"));
                }
            };
            let b = match load_log_arg(&args[2], cas) {
                Ok(bytes) => bytes,
                Err(e) => {
                    let mut msg = String::new();
                    push_json_str(&mut msg, &format!("right log: {e}"));
                    return (ExitCode::Verification as u8, format!("{{\"error\":{msg}}}\n"));
                }
            };
            match first_divergence(&a, &b) {
                Ok(None) => (0, "{\"equal\":true,\"divergence\":null}\n".into()),
                Ok(Some(d)) => {
                    let (mut ks, mut ls, mut rs) = (String::new(), String::new(), String::new());
                    push_json_str(&mut ks, &d.key);
                    push_json_str(&mut ls, &d.left);
                    push_json_str(&mut rs, &d.right);
                    (
                        ExitCode::Verification as u8,
                        format!("{{\"equal\":false,\"divergence\":{{\"seq\":{},\"key\":{ks},\"left\":{ls},\"right\":{rs}}}}}\n", d.seq),
                    )
                }
                Err(e) => {
                    let mut msg = String::new();
                    push_json_str(&mut msg, &e.to_string());
                    (ExitCode::Verification as u8, format!("{{\"error\":{msg}}}\n"))
                }
            }
        }
        "replay" if args.len() == 2 => {
            let pack_res = if args[1].starts_with("blake3:") {
                cas.ok_or_else(|| TestlogError::Replay("CAS required for blake3: crash_pack".into()))
                    .and_then(|c| CrashPack::load_from_cas(c, &args[1]))
            } else {
                read_regular_bounded_opt(Path::new(&args[1]), MAX_LOG_BYTES)
                    .map_err(|e| TestlogError::Io(e.to_string()))
                    .and_then(|o| o.ok_or_else(|| TestlogError::Io("crash_pack file not found".into())))
                    .and_then(|b| CrashPack::from_bytes(&b))
            };
            match pack_res.and_then(|p| replay_with_context(&p, bin_paths, ctx)) {
                Ok(r) => {
                    let (mut ss, mut os) = (String::new(), String::new());
                    push_json_str(&mut ss, &r.step);
                    push_json_str(&mut os, &r.reproduced_outcome);
                    let rc = if r.matched { 0 } else { ExitCode::Verification as u8 };
                    (
                        rc,
                        format!(
                            "{{\"step\":{ss},\"matched\":{},\"canonical_only\":{},\"reproduced_outcome\":{os}}}\n",
                            r.matched, r.canonical_only
                        ),
                    )
                }
                Err(e) => {
                    let mut msg = String::new();
                    push_json_str(&mut msg, &e.to_string());
                    (ExitCode::Verification as u8, format!("{{\"matched\":false,\"error\":{msg}}}\n"))
                }
            }
        }
        _ => (2, "{\"error\":\"invalid testlog subcommand or arity\"}\n".into()),
    }
}
