//! Pure `FMT-ENV-1` wire-argument, protected-flag, question-card, and open-decision helpers (`BD-954`).
//!
//! All helpers operate solely on bounded `JsonValue`, `ExitCode`, and embedded `fpline-registry`
//! metadata with zero I/O or global mutable state (except the lazy embedded protected-flag table).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use fpline_registry::canonical::QuestionCard;
use fpline_registry::open_queue::{OpenStatus, parse_iso_timestamp_unix_secs};

use crate::{ExitCode, JsonValue, json};

/// Collapse control characters and whitespace into single spaces, cap at 480 bytes, and fall back
/// to `fallback` if empty.
#[must_use]
pub fn sanitize_envelope_token(input: &str, fallback: &str) -> String {
    let (mut out, mut prev_space) = (String::new(), true);
    for ch in input.chars() {
        if out.len() >= 480 {
            break;
        }
        if ch.is_control() || ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    let trimmed = out.trim();
    if trimmed.is_empty() {
        fallback.to_owned()
    } else {
        trimmed.to_owned()
    }
}

#[must_use]
pub fn json_u64(v: &JsonValue) -> Option<u64> {
    match v {
        JsonValue::Number(s) => s.parse().ok(),
        _ => None,
    }
}

pub fn optional_str_arg<'a>(
    args: &'a BTreeMap<String, JsonValue>,
    key: &str,
    default: &'a str,
) -> Result<&'a str, &'static str> {
    match args.get(key) {
        None | Some(JsonValue::Null) => Ok(default),
        Some(JsonValue::String(s)) => Ok(s.as_str()),
        Some(_) => Err("expected string argument"),
    }
}

pub fn optional_opt_str_arg(
    args: &BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<Option<String>, &'static str> {
    match args.get(key) {
        None | Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err("expected string argument"),
    }
}

pub fn optional_nonblank_str_arg(
    args: &BTreeMap<String, JsonValue>,
    key: &str,
    default: &str,
) -> Result<String, String> {
    let s = optional_str_arg(args, key, default).map_err(str::to_owned)?;
    if s.trim().is_empty() {
        Err(format!("{key} must not be blank."))
    } else {
        Ok(s.to_owned())
    }
}

pub fn insert_idem_fields(
    map: &mut BTreeMap<String, JsonValue>,
    key: &str,
    req_digest: &str,
    principal: &str,
    status_ref: &str,
    outcome: Option<&str>,
) {
    for (k, v) in [
        ("_idem_key", key),
        ("_idem_req_digest", req_digest),
        ("_idem_principal", principal),
        ("_idem_status_ref", status_ref),
    ] {
        map.insert(k.into(), JsonValue::string(v));
    }
    if let Some(o) = outcome {
        map.insert("_idem_outcome".into(), JsonValue::string(o));
    }
}

pub fn optional_bool_arg(
    args: &BTreeMap<String, JsonValue>,
    key: &str,
    default: bool,
) -> Result<bool, &'static str> {
    match args.get(key) {
        None | Some(JsonValue::Null) => Ok(default),
        Some(JsonValue::Bool(b)) => Ok(*b),
        Some(_) => Err("expected boolean argument"),
    }
}

pub fn optional_u32_arg(
    args: &BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<Option<u32>, &'static str> {
    match args.get(key) {
        None | Some(JsonValue::Null) => Ok(None),
        Some(v) => json_u64(v)
            .and_then(|n| u32::try_from(n).ok())
            .map(Some)
            .ok_or("expected unsigned 32-bit integer argument"),
    }
}

pub fn parse_optional_decimal_bound(
    args: &BTreeMap<String, JsonValue>,
    mantissa_key: &str,
    scale_key: &str,
    default_scale: u8,
) -> Result<Option<(i128, u8)>, String> {
    let Some(val) = args.get(mantissa_key) else {
        return Ok(None);
    };
    if matches!(val, JsonValue::Null) {
        return Ok(None);
    }
    let Some(s) = val.as_str() else {
        return Err(format!(
            "{mantissa_key} must be an exact signed i128 integer string"
        ));
    };
    let mantissa: i128 = s.parse().map_err(|_| {
        format!("{mantissa_key} must be an exact signed i128 integer string")
    })?;
    let scale = match args.get(scale_key) {
        None | Some(JsonValue::Null) => default_scale,
        Some(v) => json_u64(v)
            .and_then(|n| u8::try_from(n).ok())
            .ok_or_else(|| format!("{scale_key} must be an unsigned u8 integer"))?,
    };
    Ok(Some((mantissa, scale)))
}

#[must_use]
pub fn parse_strict_i128_field(m: &BTreeMap<String, JsonValue>, key: &str) -> Option<i128> {
    match m.get(key) {
        Some(JsonValue::Number(s) | JsonValue::String(s)) if s != "-0" => {
            let d = s.strip_prefix('-').unwrap_or(s);
            (!d.is_empty()
                && d.bytes().all(|b| b.is_ascii_digit())
                && !(d.len() > 1 && d.starts_with('0')))
            .then(|| s.parse::<i128>().ok())
            .flatten()
        }
        _ => None,
    }
}

#[must_use]
pub fn parse_strict_i64_field(m: &BTreeMap<String, JsonValue>, key: &str) -> Option<i64> {
    parse_strict_i128_field(m, key).and_then(|v| i64::try_from(v).ok())
}

#[must_use]
pub fn is_valid_wire_verb(value: &str) -> bool {
    value.len() <= 256
        && value.contains('.')
        && !value.split('.').any(|p| {
            p.is_empty()
                || !p.as_bytes()[0].is_ascii_lowercase()
                || !p
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        })
}

#[must_use]
pub fn normalize_flag_key(s: &str) -> String {
    s.bytes()
        .filter(|b| b.is_ascii_alphanumeric())
        .map(|b| b.to_ascii_lowercase() as char)
        .collect()
}

#[must_use]
pub fn protected_flag_key_set() -> &'static BTreeSet<String> {
    static SET: OnceLock<BTreeSet<String>> = OnceLock::new();
    SET.get_or_init(|| {
        let cf = fpline_registry::canonical::CanonicalFlags::embedded();
        let mut out = BTreeSet::new();
        for row in cf.flags() {
            out.insert(normalize_flag_key(&row.name));
            if let Some((head, rest)) = row.name.split_once('_')
                && head.len() >= 4
                && !head.ends_with("ed")
                && !head.ends_with("ing")
            {
                out.insert(normalize_flag_key(&format!("{head}ed_{rest}")));
            }
            for alias in &row.retired_aliases {
                out.insert(normalize_flag_key(alias));
            }
        }
        for (alias, _) in cf.retired_flags() {
            out.insert(normalize_flag_key(alias));
        }
        out
    })
}

#[must_use]
pub fn args_contain_protected_flag_key(args: &BTreeMap<String, JsonValue>) -> bool {
    fn walk_obj(
        map: &BTreeMap<String, JsonValue>,
        set: &BTreeSet<String>,
        depth: usize,
    ) -> bool {
        if depth > json::MAX_DEPTH {
            return true;
        }
        map.iter().any(|(k, v)| {
            let n = normalize_flag_key(k);
            (!n.is_empty() && set.contains(&n)) || walk_val(v, set, depth + 1)
        })
    }
    fn walk_val(val: &JsonValue, set: &BTreeSet<String>, depth: usize) -> bool {
        if depth > json::MAX_DEPTH {
            return true;
        }
        match val {
            JsonValue::Object(m) => walk_obj(m, set, depth),
            JsonValue::Array(a) => a.iter().any(|x| walk_val(x, set, depth + 1)),
            _ => false,
        }
    }
    walk_obj(args, protected_flag_key_set(), 0)
}

pub fn parse_string_list_arg(
    args: &BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<Vec<String>, String> {
    match args.get(key) {
        None | Some(JsonValue::Null) => Ok(Vec::new()),
        Some(JsonValue::String(s)) => Ok(s
            .split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(ToOwned::to_owned)
            .collect()),
        Some(JsonValue::Array(items)) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                let Some(s) = item.as_str() else {
                    return Err(format!("{key} array entries must be strings"));
                };
                if !s.trim().is_empty() {
                    out.push(s.trim().to_owned());
                }
            }
            Ok(out)
        }
        Some(_) => Err(format!(
            "{key} must be a string array or comma-separated string"
        )),
    }
}

#[must_use]
pub const fn exit_for_code(code: u16) -> ExitCode {
    match code {
        300..=399 | 618 => ExitCode::Authorization,
        560 | 561 => ExitCode::Conflict,
        540..=542 => ExitCode::Degraded,
        505 => ExitCode::Indeterminate,
        _ => ExitCode::DomainLaw,
    }
}

pub fn parse_int_arg<T: std::str::FromStr>(
    args: &BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<T, String> {
    let Some(JsonValue::Number(s) | JsonValue::String(s)) = args.get(key) else {
        return Err(format!("missing or non-integer `{key}`"));
    };
    let d = s.strip_prefix('-').unwrap_or(s);
    if d.is_empty()
        || !d.bytes().all(|b| b.is_ascii_digit())
        || s == "-0"
        || (d.len() > 1 && d.starts_with('0'))
    {
        return Err(format!("`{key}` must be a canonical ASCII integer"));
    }
    s.parse::<T>()
        .map_err(|_| format!("`{key}` integer out of range"))
}

pub fn parse_str_arr(
    args: &BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<Vec<String>, String> {
    match args.get(key) {
        None | Some(JsonValue::Null) => Ok(Vec::new()),
        Some(JsonValue::Array(a)) => a
            .iter()
            .map(|v| {
                v.as_str()
                    .map(ToOwned::to_owned)
                    .ok_or_else(|| format!("`{key}` items must be strings"))
            })
            .collect(),
        Some(_) => Err(format!("`{key}` must be an array of strings")),
    }
}

pub fn parse_opt_i128_arg(
    args: &BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<Option<i128>, String> {
    if args.get(key).is_none_or(|x| matches!(x, JsonValue::Null)) {
        Ok(None)
    } else {
        parse_int_arg::<i128>(args, key).map(Some)
    }
}

pub fn parse_str_map(
    args: &BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<BTreeMap<String, String>, String> {
    match args.get(key) {
        None | Some(JsonValue::Null) => Ok(BTreeMap::new()),
        Some(JsonValue::Object(m)) => m
            .iter()
            .map(|(k, v)| {
                v.as_str()
                    .map(|s| (k.clone(), s.to_owned()))
                    .ok_or_else(|| format!("`{key}.{k}` must be a string"))
            })
            .collect(),
        Some(_) => Err(format!("`{key}` must be a JSON object of strings")),
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OpenDecisionEval {
    pub effective_status: OpenStatus,
    pub closed_by: Option<String>,
    pub active_scopes: Vec<String>,
    pub expired_count: usize,
}

#[must_use]
pub fn decision_time(record: &JsonValue) -> Option<i64> {
    parse_iso_timestamp_unix_secs(record.get("decided_at")?.as_str()?).ok()
}

#[must_use]
pub fn evaluate_open_decisions(
    base_status: OpenStatus,
    history: &[JsonValue],
    as_of_unix: i64,
) -> OpenDecisionEval {
    let mut superseded = BTreeSet::new();
    let mut dated = BTreeMap::new();
    let visible: Vec<_> = history
        .iter()
        .filter_map(|record| {
            let when = decision_time(record).filter(|when| *when <= as_of_unix)?;
            let id = record.get("odr_id")?.as_str()?;
            if let Some(prior) = record.get("supersedes").and_then(JsonValue::as_str)
                && dated.get(prior).is_some_and(|&time| time <= when)
            {
                superseded.insert(prior);
            }
            dated.insert(id, when);
            Some((id, when, record))
        })
        .collect();

    let mut unconditional = None;
    let mut active_scopes = Vec::new();
    let mut expired_count = 0;
    for (id, when, record) in visible {
        if let Some(expiry) = record.get("expires_at").and_then(JsonValue::as_str) {
            let Ok(expires_at) = parse_iso_timestamp_unix_secs(expiry) else {
                continue;
            };
            if expires_at < as_of_unix {
                expired_count += 1;
                continue;
            }
        }
        // Expiry leaves the supersession recorded. It cannot revive the prior approval.
        if superseded.contains(id) {
            continue;
        }
        if let Some(scope) = record
            .get("scope")
            .and_then(JsonValue::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if !active_scopes.iter().any(|existing| existing == scope) {
                active_scopes.push(scope.to_owned());
            }
        } else if unconditional.is_none_or(|(_, previous)| when >= previous) {
            unconditional = Some((id, when));
        }
    }
    let closed_by = unconditional.map(|(id, _)| id.to_owned());
    let effective_status = if closed_by.is_some() {
        OpenStatus::Resolved
    } else if !active_scopes.is_empty() {
        OpenStatus::Partial
    } else {
        base_status
    };
    OpenDecisionEval {
        effective_status,
        closed_by,
        active_scopes,
        expired_count,
    }
}

#[must_use]
pub fn question_card_summary(c: &QuestionCard) -> JsonValue {
    JsonValue::Object(BTreeMap::from([
        ("id".into(), JsonValue::string(&c.id)),
        ("reader".into(), JsonValue::string(&c.reader)),
        ("audience".into(), JsonValue::string(&c.audience)),
        ("owner".into(), JsonValue::string(&c.owner)),
        ("question".into(), JsonValue::string(&c.question)),
        ("milestone".into(), JsonValue::string(&c.milestone)),
        ("status".into(), JsonValue::string(&c.status)),
        ("fixture".into(), JsonValue::string(&c.fixture)),
        (
            "modes".into(),
            JsonValue::Array(c.modes.iter().map(JsonValue::string).collect()),
        ),
    ]))
}

#[must_use]
pub fn question_card_full(c: &QuestionCard) -> JsonValue {
    let slots = c
        .slots
        .iter()
        .map(|s| {
            JsonValue::Object(BTreeMap::from([
                ("name".into(), JsonValue::string(&s.name)),
                ("kind".into(), JsonValue::string(&s.kind)),
                ("required".into(), JsonValue::Bool(s.required)),
                (
                    "default".into(),
                    s.default.as_ref().map_or(JsonValue::Null, JsonValue::string),
                ),
            ]))
        })
        .collect();
    let recipe = c
        .recipe
        .iter()
        .map(|st| {
            JsonValue::Object(BTreeMap::from([
                ("verb".into(), JsonValue::string(&st.verb)),
                ("class".into(), JsonValue::string(&st.class)),
                ("args".into(), JsonValue::Object(st.args.iter()
                    .map(|(k, v)| (k.clone(), JsonValue::string(v))).collect())),
                ("page_limit".into(), JsonValue::unsigned(u64::from(st.page_limit))),
            ]))
        })
        .collect();
    JsonValue::Object(BTreeMap::from([
        ("id".into(), JsonValue::string(&c.id)),
        ("reader".into(), JsonValue::string(&c.reader)),
        ("audience".into(), JsonValue::string(&c.audience)),
        ("sources".into(), JsonValue::Array(c.sources.iter().map(JsonValue::string).collect())),
        ("access".into(), c.access.as_ref().map_or(JsonValue::Null, JsonValue::string)),
        ("question".into(), JsonValue::string(&c.question)),
        ("slots".into(), JsonValue::Array(slots)),
        (
            "modes".into(),
            JsonValue::Array(c.modes.iter().map(JsonValue::string).collect()),
        ),
        ("recipe".into(), JsonValue::Array(recipe)),
        (
            "answer_fields".into(),
            JsonValue::Array(c.answer_fields.iter().map(JsonValue::string).collect()),
        ),
        (
            "expected_refusals".into(),
            JsonValue::Array(
                c.expected_refusals
                    .iter()
                    .map(|r| JsonValue::unsigned(u64::from(*r)))
                    .collect(),
            ),
        ),
        ("owner".into(), JsonValue::string(&c.owner)),
        ("milestone".into(), JsonValue::string(&c.milestone)),
        ("fixture".into(), JsonValue::string(&c.fixture)),
        ("status".into(), JsonValue::string(&c.status)),
    ]))
}

/// Single-pass `{slot}` expander: never re-expands `{...}` inside bound values, preserves literal
/// `{` in caller values, and returns `None` if any template `{placeholder}` is unbound.
pub fn expand_slot_template(
    template: &str,
    slots: &BTreeMap<String, String>,
) -> Result<Option<String>, &'static str> {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    let mut missing = false;
    while let Some(open) = rest.find('{') {
        let prefix = &rest[..open];
        if prefix.contains('}') {
            return Err("unmatched '}' in question recipe template");
        }
        if !missing {
            out.push_str(prefix);
        }
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            return Err("unclosed '{' in question recipe template");
        };
        let key = &after[..close];
        if key.is_empty() || key.contains('{') {
            return Err("malformed placeholder in question recipe template");
        }
        match slots.get(key) {
            Some(val) if !missing => out.push_str(val),
            Some(_) => {}
            None => missing = true,
        }
        rest = &after[close + 1..];
    }
    if rest.contains('}') {
        return Err("unmatched '}' in question recipe template");
    }
    if missing {
        return Ok(None);
    }
    out.push_str(rest);
    Ok(Some(out))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredIdempotencyRecord {
    pub key: String,
    pub request_digest: String,
    pub origin_principal: String,
    pub status_ref: String,
    pub outcome_json: String,
}

pub fn parse_idempotency_table_json(
    bytes: &[u8],
) -> Result<BTreeMap<String, StoredIdempotencyRecord>, String> {
    let parsed = json::parse(bytes).map_err(|e| format!("parse idempotency table: {e}"))?;
    let mut records = BTreeMap::new();
    if let JsonValue::Array(items) = parsed {
        for item in items {
            let req = |k: &str| {
                item.get(k)
                    .and_then(JsonValue::as_str)
                    .map(ToOwned::to_owned)
                    .ok_or_else(|| format!("idempotency entry missing {k}"))
            };
            let key = req("key")?;
            let rec = StoredIdempotencyRecord {
                key: key.clone(),
                request_digest: req("request_digest")?,
                origin_principal: req("origin_principal")?,
                status_ref: req("status_ref")?,
                outcome_json: req("outcome_json")?,
            };
            records.insert(key, rec);
        }
    }
    Ok(records)
}

pub fn encode_idempotency_table_json(
    records: &BTreeMap<String, StoredIdempotencyRecord>,
) -> Result<Vec<u8>, String> {
    let arr: Vec<JsonValue> = records
        .values()
        .map(|r| {
            JsonValue::Object(BTreeMap::from([
                ("key".into(), JsonValue::string(&r.key)),
                ("origin_principal".into(), JsonValue::string(&r.origin_principal)),
                ("outcome_json".into(), JsonValue::string(&r.outcome_json)),
                ("request_digest".into(), JsonValue::string(&r.request_digest)),
                ("status_ref".into(), JsonValue::string(&r.status_ref)),
            ]))
        })
        .collect();
    json::encode(&JsonValue::Array(arr)).map_err(|e| format!("encode idempotency table: {e}"))
}

pub fn opt_str_field<'a>(
    m: &'a BTreeMap<String, JsonValue>,
    k: &str,
    default: &'a str,
) -> Result<&'a str, String> {
    match m.get(k) {
        None | Some(JsonValue::Null) => Ok(default),
        Some(JsonValue::String(s)) => Ok(s.as_str()),
        Some(_) => Err(format!("`{k}` must be a string")),
    }
}

pub fn opt_usize_field(
    m: &BTreeMap<String, JsonValue>,
    k: &str,
    default: usize,
) -> Result<usize, String> {
    match m.get(k) {
        None | Some(JsonValue::Null) => Ok(default),
        Some(v) => json_u64(v)
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(|| format!("`{k}` must be a non-negative integer")),
    }
}

pub fn parse_f64_val(v: &JsonValue, label: &str) -> Result<f64, String> {
    let s = match v {
        JsonValue::String(s) | JsonValue::Number(s) => s.as_str(),
        _ => return Err(format!("{label} must be finite decimal string or number")),
    };
    let parsed = s
        .trim()
        .parse::<f64>()
        .map_err(|_| format!("{label} is not a valid f64"))?;
    if !parsed.is_finite() {
        return Err(format!("{label} must be finite"));
    }
    Ok(parsed)
}

pub fn parse_f64_field(m: &BTreeMap<String, JsonValue>, k: &str) -> Result<f64, String> {
    m.get(k)
        .ok_or_else(|| format!("missing `{k}`"))
        .and_then(|v| parse_f64_val(v, k))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_arg_and_slot_helpers_work() {
        assert_eq!(sanitize_envelope_token("  hi\n\tthere ", "x"), "hi there");
        assert_eq!(sanitize_envelope_token(" \t\r ", "fallback"), "fallback");
        assert!(is_valid_wire_verb("ratebase.screen"));
        assert!(!is_valid_wire_verb("Ratebase.screen"));
        assert!(!is_valid_wire_verb("nodot"));

        let mut args = BTreeMap::new();
        args.insert("n".into(), JsonValue::Number("42".into()));
        args.insert("bad_zero".into(), JsonValue::String("-0".into()));
        args.insert("lead".into(), JsonValue::String("01".into()));
        assert_eq!(parse_int_arg::<u64>(&args, "n"), Ok(42));
        assert!(parse_int_arg::<i64>(&args, "bad_zero").is_err());
        assert!(parse_int_arg::<i64>(&args, "lead").is_err());

        let slots = BTreeMap::from([
            ("a".into(), "{b}".into()),
            ("b".into(), "expanded".into()),
        ]);
        assert_eq!(expand_slot_template("{a}", &slots), Ok(Some("{b}".into())));
        assert_eq!(expand_slot_template("{missing}", &slots), Ok(None));
        assert!(expand_slot_template("{unclosed", &slots).is_err());
        assert!(expand_slot_template("extra}", &slots).is_err());
    }

    #[test]
    fn protected_flag_keys_detect_nested_and_past_tense() {
        let canonical = fpline_registry::canonical::CanonicalFlags::embedded();
        let first_flag = canonical.flags().first().expect("canonical flag").name.clone();
        let mut nested = BTreeMap::new();
        nested.insert(first_flag, JsonValue::Bool(false));
        let args = BTreeMap::from([("wrap".into(), JsonValue::Object(nested))]);
        assert!(args_contain_protected_flag_key(&args));
        let safe = BTreeMap::from([("recipe".into(), JsonValue::string("kahn"))]);
        assert!(!args_contain_protected_flag_key(&safe));
    }

    #[test]
    fn open_decision_supersession_not_revived_by_expiry() {
        let hist = vec![
            JsonValue::Object(BTreeMap::from([
                ("odr_id".into(), JsonValue::string("odr_1")),
                ("decided_at".into(), JsonValue::string("2026-01-01T00:00:00Z")),
            ])),
            JsonValue::Object(BTreeMap::from([
                ("odr_id".into(), JsonValue::string("odr_2")),
                ("decided_at".into(), JsonValue::string("2026-02-01T00:00:00Z")),
                ("supersedes".into(), JsonValue::string("odr_1")),
                ("expires_at".into(), JsonValue::string("2026-03-01T00:00:00Z")),
            ])),
        ];
        let after = parse_iso_timestamp_unix_secs("2026-04-01T00:00:00Z").unwrap();
        let ev = evaluate_open_decisions(OpenStatus::Open, &hist, after);
        assert_eq!(ev.effective_status, OpenStatus::Open);
        assert_eq!(ev.closed_by, None);
        assert_eq!(ev.expired_count, 1);
    }
}
