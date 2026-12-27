//! Pure JSON harvest plan file codec (`{ "hosts": [...], "items": [...] }`).
//!
//! Performs strict structural and typed parsing with zero filesystem or network I/O.

use crate::governor::{HostClass, HostConfig};
use fpline_formats::http_endpoint::{format_http_endpoint, parse_http_endpoint_parts};
use fpline_formats::json::{self, Value as JsonValue};

/// Parsed harvest work item from a JSON harvest plan file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarvestPlanItem {
    pub request_id: String,
    pub source_key: String,
    pub feed: String,
    pub endpoint: String,
    pub host_class: HostClass,
    pub requires_api_key: bool,
    pub terms_resolved: bool,
    pub terms_reviewed_at_unix: i64,
    pub robots_disallowed: bool,
    pub expected_format: String,
}

/// Parse a canonical `HostClass` wire label.
pub fn parse_host_class(s: &str) -> Result<HostClass, String> {
    match s {
        "ebb" => Ok(HostClass::Ebb),
        "sec_edgar" => Ok(HostClass::SecEdgar),
        "eia_api" => Ok(HostClass::EiaApi),
        "federal_bulk" => Ok(HostClass::FederalBulk),
        "elibrary" => Ok(HostClass::ELibrary),
        other => Err(format!("unknown host_class '{other}'")),
    }
}

/// Parse raw JSON bytes of a harvest plan (`{ "hosts": [...], "items": [...] }`).
pub fn parse_harvest_plan_json(
    bytes: &[u8],
) -> Result<(Vec<HostConfig>, Vec<HarvestPlanItem>), String> {
    let val = json::parse(bytes).map_err(|e| format!("parse harvest plan JSON: {e}"))?;
    let JsonValue::Object(_) = &val else {
        return Err("harvest plan root must be a JSON object".into());
    };
    let mut hosts = Vec::new();
    match val.get("hosts") {
        None | Some(JsonValue::Null) => {}
        Some(JsonValue::Array(arr)) => {
            for h in arr {
                let JsonValue::Object(_) = h else {
                    return Err("host entry must be a JSON object".into());
                };
                let host = req_str(h, "host")?;
                let class = parse_host_class(opt_str(h, "class", "federal_bulk")?)?;
                let initial = opt_u32(h, "initial_backoff_seconds", 2)?;
                let max = opt_u32(h, "maximum_backoff_seconds", 60)?;
                hosts.push(HostConfig {
                    host,
                    class,
                    initial_backoff_seconds: initial,
                    maximum_backoff_seconds: max,
                });
            }
        }
        Some(_) => return Err("field 'hosts' must be a JSON array".into()),
    }
    let Some(JsonValue::Array(raw_items)) = val.get("items") else {
        return Err("harvest plan must contain an 'items' array".into());
    };
    let infer_hosts = hosts.is_empty();
    let mut items = Vec::with_capacity(raw_items.len());
    for raw in raw_items {
        let JsonValue::Object(_) = raw else {
            return Err("harvest item must be a JSON object".into());
        };
        let endpoint_raw = req_str(raw, "endpoint")?;
        let parsed_ep = parse_http_endpoint_parts(&endpoint_raw).ok();
        let endpoint = match parsed_ep {
            Some((ref s, ref h, p, ref pq)) => format_http_endpoint(s, h, p, pq),
            None => endpoint_raw,
        };
        let host_class = parse_host_class(opt_str(raw, "host_class", "federal_bulk")?)?;
        let item = HarvestPlanItem {
            request_id: req_str(raw, "request_id")?,
            source_key: req_str(raw, "source_key")?,
            feed: opt_str(raw, "feed", "public.feed")?.to_owned(),
            endpoint,
            host_class,
            requires_api_key: json_bool(raw, "requires_api_key", false)?,
            terms_resolved: json_bool(raw, "terms_resolved", false)?,
            terms_reviewed_at_unix: opt_i64(raw, "terms_reviewed_at_unix", 0)?,
            robots_disallowed: json_bool(raw, "robots_disallowed", false)?,
            expected_format: opt_str(raw, "expected_format", "application/octet-stream")?
                .to_owned(),
        };
        if infer_hosts
            && let Some((_, host, _, _)) = parsed_ep
            && !hosts.iter().any(|h| h.host == host)
        {
            hosts.push(HostConfig {
                host,
                class: host_class,
                initial_backoff_seconds: 2,
                maximum_backoff_seconds: 60,
            });
        }
        items.push(item);
    }
    if hosts.is_empty() {
        return Err("harvest plan requires at least one host configuration".into());
    }
    Ok((hosts, items))
}

fn req_str(obj: &JsonValue, key: &str) -> Result<String, String> {
    match obj.get(key) {
        Some(JsonValue::String(s))
            if !s.is_empty() && s == s.trim() && !s.bytes().any(|b| b < 0x20 || b == 0x7f) =>
        {
            Ok(s.clone())
        }
        Some(JsonValue::String(_)) => {
            Err(format!("field '{key}' must be a non-empty trimmed control-free string"))
        }
        _ => Err(format!("missing required string field '{key}'")),
    }
}

fn opt_str<'a>(obj: &'a JsonValue, key: &str, default: &'a str) -> Result<&'a str, String> {
    match obj.get(key) {
        None => Ok(default),
        Some(JsonValue::String(s))
            if !s.is_empty() && s == s.trim() && !s.bytes().any(|b| b < 0x20 || b == 0x7f) =>
        {
            Ok(s.as_str())
        }
        Some(JsonValue::String(_)) => {
            Err(format!("field '{key}' must be a non-empty trimmed control-free string"))
        }
        Some(_) => Err(format!("field '{key}' must be a string")),
    }
}

fn json_bool(obj: &JsonValue, key: &str, default: bool) -> Result<bool, String> {
    match obj.get(key) {
        None => Ok(default),
        Some(JsonValue::Bool(b)) => Ok(*b),
        Some(_) => Err(format!("field '{key}' must be a boolean")),
    }
}

fn opt_u32(obj: &JsonValue, key: &str, default: u32) -> Result<u32, String> {
    match obj.get(key) {
        None => Ok(default),
        Some(JsonValue::Number(s) | JsonValue::String(s))
            if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) =>
        {
            s.parse::<u32>()
                .map_err(|_| format!("field '{key}' exceeds u32 range"))
        }
        Some(_) => Err(format!("field '{key}' must be an unsigned u32 integer")),
    }
}

fn opt_i64(obj: &JsonValue, key: &str, default: i64) -> Result<i64, String> {
    match obj.get(key) {
        None => Ok(default),
        Some(JsonValue::Number(s) | JsonValue::String(s))
            if !s.strip_prefix('-').unwrap_or(s).is_empty()
                && s.strip_prefix('-').unwrap_or(s).bytes().all(|b| b.is_ascii_digit()) =>
        {
            s.parse::<i64>()
                .map_err(|_| format!("field '{key}' exceeds i64 range"))
        }
        Some(_) => Err(format!("field '{key}' must be an integer")),
    }
}

/// Encode a checksummed per-request harvester binding JSON envelope (`BD-954`).
pub fn encode_harvest_binding_envelope(
    request_id: &str,
    source_key: &str,
    feed: &str,
    canon_endpoint: &str,
) -> Result<Vec<u8>, String> {
    encode_capture_binding(request_id, source_key, feed, canon_endpoint, None)
}

/// Bind a completed request to the exact CELL-SRC payload (identical for
/// direct and outbox delivery). Older route-only bindings remain suitable
/// for duplicate suppression but cannot establish which bytes were fetched.
pub fn encode_capture_binding(
    request_id: &str,
    source_key: &str,
    feed: &str,
    canon_endpoint: &str,
    capture: Option<fpline_core::Digest>,
) -> Result<Vec<u8>, String> {
    let mut fields = vec![
        ("request_id".into(), JsonValue::string(request_id)),
        ("source_key".into(), JsonValue::string(source_key)),
        ("feed".into(), JsonValue::string(feed)),
        ("endpoint".into(), JsonValue::string(canon_endpoint)),
    ];
    if let Some(digest) = capture {
        fields.push(("capture_blake3".into(), JsonValue::string(digest.to_hex())));
    }
    let payload_val = JsonValue::Object(fields);
    let bp_bytes = json::encode_sorted(&payload_val).map_err(|e| format!("encode binding payload: {e}"))?;
    let bp_str = String::from_utf8(bp_bytes).map_err(|e| format!("utf8 binding: {e}"))?;
    let env_val = JsonValue::Object(vec![
        ("payload_blake3".into(), JsonValue::string(fpline_core::hash::hash(bp_str.as_bytes()).to_hex())),
        ("payload_json".into(), JsonValue::string(bp_str)),
    ]);
    json::encode_sorted(&env_val).map_err(|e| format!("encode binding env: {e}"))
}

/// Verify a checksummed harvester binding JSON envelope against an expected item (`BD-954`).
pub fn verify_harvest_binding_envelope(
    raw: &[u8],
    path_label: &str,
    request_id: &str,
    source_key: &str,
    feed: &str,
    canon_endpoint: &str,
) -> Result<bool, String> {
    let env = json::parse(raw).map_err(|e| format!("corrupt binding JSON {path_label}: {e}"))?;
    let ps = env
        .get("payload_json")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| format!("missing payload_json in {path_label}"))?;
    let exp = env
        .get("payload_blake3")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| format!("missing payload_blake3 in {path_label}"))?;
    if fpline_core::hash::hash(ps.as_bytes()).to_hex() != exp {
        return Err(format!("corrupt binding checksum in {path_label}"));
    }
    let v = json::parse(ps.as_bytes())
        .map_err(|e| format!("corrupt binding payload in {path_label}: {e}"))?;
    if v.get("request_id").and_then(JsonValue::as_str) != Some(request_id) {
        return Err(format!("binding request_id mismatch in {path_label}"));
    }
    Ok(v.get("endpoint")
        .and_then(JsonValue::as_str)
        .is_some_and(|ep| fpline_formats::http_endpoint::norm_http_endpoint(ep) == canon_endpoint)
        && v.get("source_key").and_then(JsonValue::as_str) == Some(source_key)
        && v.get("feed").and_then(JsonValue::as_str) == Some(feed))
}

/// Persisted HTTP conditional-GET validator (`ETag` / `Last-Modified`) per canonical endpoint.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CachedHttpValidator {
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub cas_root: String,
    pub raw_sha256: String,
    pub bytes: u64,
    pub retrieved_at_unix: i64,
}

pub fn sanitize_http_validator_val(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 1024 || trimmed.bytes().any(|b| !(0x20..0x7f).contains(&b)) {
        None
    } else {
        Some(trimmed)
    }
}

pub fn header_value_ci<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .and_then(|(_, v)| sanitize_http_validator_val(v))
}

pub fn load_validator_cache_json(
    raw: &[u8],
) -> Result<std::collections::BTreeMap<String, CachedHttpValidator>, String> {
    let val = json::parse(raw).map_err(|e| format!("parse validator cache: {e}"))?;
    let JsonValue::Object(entries) = val else {
        return Err("validator cache root must be object".into());
    };
    let mut out = std::collections::BTreeMap::new();
    for (ep, v) in entries {
        let cas_root = v.get("cas_root").and_then(JsonValue::as_str).ok_or("validator missing cas_root")?.to_owned();
        let raw_sha256 = v.get("raw_sha256").and_then(JsonValue::as_str).ok_or("validator missing raw_sha256")?.to_owned();
        let bytes = v.get("bytes").and_then(|n| match n { JsonValue::Number(s) => s.parse::<u64>().ok(), _ => None }).unwrap_or(0);
        let retrieved_at_unix = v.get("retrieved_at_unix").and_then(|n| match n { JsonValue::Number(s) => s.parse::<i64>().ok(), _ => None }).unwrap_or(0);
        let etag = v.get("etag").and_then(JsonValue::as_str).and_then(sanitize_http_validator_val).map(ToOwned::to_owned);
        let last_modified = v.get("last_modified").and_then(JsonValue::as_str).and_then(sanitize_http_validator_val).map(ToOwned::to_owned);
        out.insert(ep, CachedHttpValidator { etag, last_modified, cas_root, raw_sha256, bytes, retrieved_at_unix });
    }
    Ok(out)
}

pub fn encode_validator_cache_json(
    cache: &std::collections::BTreeMap<String, CachedHttpValidator>,
) -> Result<Vec<u8>, String> {
    let mut entries = Vec::with_capacity(cache.len());
    for (ep, v) in cache {
        let mut fields = vec![
            ("cas_root".into(), JsonValue::string(&v.cas_root)),
            ("raw_sha256".into(), JsonValue::string(&v.raw_sha256)),
            ("bytes".into(), JsonValue::unsigned(v.bytes)),
            ("retrieved_at_unix".into(), JsonValue::Number(v.retrieved_at_unix.to_string())),
        ];
        if let Some(ref e) = v.etag { fields.push(("etag".into(), JsonValue::string(e))); }
        if let Some(ref lm) = v.last_modified { fields.push(("last_modified".into(), JsonValue::string(lm))); }
        entries.push((ep.clone(), JsonValue::Object(fields)));
    }
    let mut bytes = json::encode_sorted(&JsonValue::Object(entries)).map_err(|e| format!("encode validator cache: {e}"))?;
    bytes.push(b'\n');
    Ok(bytes)
}

/// Wire projection of one harvester item outcome (keeps JSON codec in `fpline-harvest`).
pub enum HarvestOutcomeWire<'a> {
    Stored {
        request_id: &'a str,
        source_key: &'a str,
        endpoint: &'a str,
        cas_root: &'a str,
        raw_sha256: &'a str,
        bytes: u64,
        cell_src_seq: u64,
        receipt_digest: &'a str,
    },
    NotModified {
        request_id: &'a str,
        source_key: &'a str,
        endpoint: &'a str,
        cached_cas_root: &'a str,
        cached_raw_sha256: &'a str,
        etag: Option<&'a str>,
        last_modified: Option<&'a str>,
    },
    AlreadyCompleted {
        request_id: &'a str,
        source_key: &'a str,
    },
    Refused {
        request_id: &'a str,
        source_key: &'a str,
        code: u16,
        title: &'a str,
        detail: &'a str,
        network_attempted: bool,
    },
    HttpError {
        request_id: &'a str,
        source_key: &'a str,
        status: u16,
        consecutive_failures: u32,
        paused: bool,
    },
    TransportError {
        request_id: &'a str,
        source_key: &'a str,
        detail: &'a str,
        consecutive_failures: u32,
        paused: bool,
    },
}

fn outcome_wire_value(o: &HarvestOutcomeWire<'_>) -> JsonValue {
    let j = |s: &str| JsonValue::string(s);
    let u = JsonValue::unsigned;
    JsonValue::Object(match o {
        HarvestOutcomeWire::Stored { request_id, source_key, endpoint, cas_root, raw_sha256, bytes, cell_src_seq, receipt_digest } => vec![
            ("status".into(), j("stored")), ("request_id".into(), j(request_id)), ("source_key".into(), j(source_key)),
            ("endpoint".into(), j(endpoint)), ("cas_root".into(), j(cas_root)), ("raw_sha256".into(), j(raw_sha256)),
            ("bytes".into(), u(*bytes)), ("cell_src_seq".into(), u(*cell_src_seq)),
            ("receipt_digest".into(), j(receipt_digest)), ("network_attempted".into(), JsonValue::Bool(true)),
        ],
        HarvestOutcomeWire::NotModified { request_id, source_key, endpoint, cached_cas_root, cached_raw_sha256, etag, last_modified } => {
            let mut v = vec![
                ("status".into(), j("not_modified")), ("http_status".into(), u(304)), ("request_id".into(), j(request_id)),
                ("source_key".into(), j(source_key)), ("endpoint".into(), j(endpoint)),
                ("cached_cas_root".into(), j(cached_cas_root)), ("cached_raw_sha256".into(), j(cached_raw_sha256)),
                ("network_attempted".into(), JsonValue::Bool(true)),
            ];
            if let Some(e) = etag { v.push(("etag".into(), j(e))); }
            if let Some(lm) = last_modified { v.push(("last_modified".into(), j(lm))); }
            v
        }
        HarvestOutcomeWire::AlreadyCompleted { request_id, source_key } => vec![
            ("status".into(), j("already_completed")), ("request_id".into(), j(request_id)),
            ("source_key".into(), j(source_key)), ("network_attempted".into(), JsonValue::Bool(false)),
        ],
        HarvestOutcomeWire::Refused { request_id, source_key, code, title, detail, network_attempted } => vec![
            ("status".into(), j("refused")), ("request_id".into(), j(request_id)), ("source_key".into(), j(source_key)),
            ("refusal_code".into(), u(u64::from(*code))), ("title".into(), j(title)), ("detail".into(), j(detail)),
            ("network_attempted".into(), JsonValue::Bool(*network_attempted)),
        ],
        HarvestOutcomeWire::HttpError { request_id, source_key, status, consecutive_failures, paused } => vec![
            ("status".into(), j("http_error")), ("request_id".into(), j(request_id)), ("source_key".into(), j(source_key)),
            ("http_status".into(), u(u64::from(*status))), ("consecutive_failures".into(), u(u64::from(*consecutive_failures))),
            ("paused".into(), JsonValue::Bool(*paused)), ("network_attempted".into(), JsonValue::Bool(true)),
        ],
        HarvestOutcomeWire::TransportError { request_id, source_key, detail, consecutive_failures, paused } => vec![
            ("status".into(), j("transport_error")), ("request_id".into(), j(request_id)), ("source_key".into(), j(source_key)),
            ("detail".into(), j(detail)), ("consecutive_failures".into(), u(u64::from(*consecutive_failures))),
            ("paused".into(), JsonValue::Bool(*paused)), ("network_attempted".into(), JsonValue::Bool(true)),
        ],
    })
}

pub fn encode_harvest_outcome_json(o: &HarvestOutcomeWire<'_>) -> Result<Vec<u8>, String> {
    json::encode_sorted(&outcome_wire_value(o)).map_err(|e| format!("encode harvest outcome: {e}"))
}

pub fn encode_harvest_report_json(
    items: &[HarvestOutcomeWire<'_>],
    stored_count: usize,
    not_modified_count: usize,
    refused_count: usize,
    error_count: usize,
    already_completed_count: usize,
    governor_checkpoint_digest: &str,
) -> Result<Vec<u8>, String> {
    let val = JsonValue::Object(vec![
        ("items".into(), JsonValue::Array(items.iter().map(outcome_wire_value).collect())),
        ("stored_count".into(), JsonValue::unsigned(stored_count as u64)),
        ("not_modified_count".into(), JsonValue::unsigned(not_modified_count as u64)),
        ("refused_count".into(), JsonValue::unsigned(refused_count as u64)),
        ("error_count".into(), JsonValue::unsigned(error_count as u64)),
        ("already_completed_count".into(), JsonValue::unsigned(already_completed_count as u64)),
        ("governor_checkpoint_digest".into(), JsonValue::string(governor_checkpoint_digest)),
    ]);
    json::encode_sorted(&val).map_err(|e| format!("encode harvest report: {e}"))
}

/// Check a raw `harvest.run` JSON payload against expected `(request_id, source_key, feed, canon_endpoint)`.
/// Returns `Ok(Some(true))` on match, `Ok(Some(false))` on conflict, `Ok(None)` if different request_id.
pub fn check_harvest_payload_binding(
    raw: &[u8],
    request_id: &str,
    source_key: &str,
    feed: &str,
    canon_endpoint: &str,
    label: &str,
) -> Result<Option<bool>, String> {
    let v = json::parse(raw).map_err(|e| format!("corrupt {label}: {e}"))?;
    let Some(rid) = v.get("request_id").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty()) else {
        return Err(format!("missing request_id in {label}"));
    };
    if rid != request_id { return Ok(None); }
    let same = v.get("endpoint").and_then(JsonValue::as_str)
        .is_some_and(|ep| fpline_formats::http_endpoint::norm_http_endpoint(ep) == canon_endpoint)
        && v.get("source_key").and_then(JsonValue::as_str) == Some(source_key)
        && v.get("feed").and_then(JsonValue::as_str) == Some(feed);
    Ok(Some(same))
}

/// Verify a checksummed outbox receipt envelope and check its binding against an expected item.
pub fn verify_outbox_payload_binding(
    raw: &[u8],
    sub: &str,
    path_label: &str,
    request_id: &str,
    source_key: &str,
    feed: &str,
    canon_endpoint: &str,
) -> Result<Option<bool>, String> {
    let env = json::parse(raw).map_err(|e| format!("corrupt {sub} JSON {path_label}: {e}"))?;
    let ps = env.get("payload_json").and_then(JsonValue::as_str).ok_or_else(|| format!("missing payload_json in {path_label}"))?;
    let exp = env.get("payload_blake3").and_then(JsonValue::as_str).ok_or_else(|| format!("missing payload_blake3 in {path_label}"))?;
    if fpline_core::hash::hash(ps.as_bytes()).to_hex() != exp { return Err(format!("corrupt payload_blake3 in {path_label}")); }
    check_harvest_payload_binding(ps.as_bytes(), request_id, source_key, feed, canon_endpoint, &format!("{sub} {path_label}"))
}

/// Exact, conjunctive filters over the catalog and its linked terms.
/// A family matches only whole dotted components, so "ferc" cannot match "ferc2".
#[derive(Clone, Copy, Debug, Default)]
pub struct SurveySourceFilter<'a> {
    pub tag: Option<&'a str>,
    pub family: Option<&'a str>,
    pub feeds: Option<&'a str>,
    pub licence: Option<&'a str>,
    pub access: Option<&'a str>,
}

impl SurveySourceFilter<'_> {
    pub fn validate(&self) -> Result<(), &'static str> {
        if [self.tag, self.family, self.feeds, self.licence, self.access].into_iter().flatten()
            .any(|s| s.trim().is_empty() || s.trim() != s || s.chars().any(char::is_control))
        {
            return Err("Source filters must be nonempty without padding or control characters.");
        }
        if self.family.is_some_and(|s| s.len() > 256 || s.split('.').any(|part| {
            part.is_empty() || !part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
        })) {
            return Err("family must be a lowercase source key or dotted prefix.");
        }
        if self.licence.is_some_and(|s| !matches!(s, "L0" | "L1" | "L2" | "L3" | "L4")) {
            return Err("licence must be L0, L1, L2, L3 or L4.");
        }
        if self.access.is_some_and(|s| !matches!(s, "public_keyless" | "keyed" | "private" | "walled")) {
            return Err("access must be public_keyless, keyed, private or walled.");
        }
        Ok(())
    }

    fn matches(&self, card: &fpline_registry::SourceCard, terms: &fpline_registry::AccessTerms) -> bool {
        self.tag.is_none_or(|s| card.tag == s)
            && self.family.is_none_or(|s| card.source_key.strip_prefix(s).is_some_and(|r| r.is_empty() || r.starts_with('.')))
            && self.feeds.is_none_or(|s| card.feeds.iter().any(|feed| feed == s))
            && self.licence.is_none_or(|s| terms.licence_class.as_str() == s)
            && self.access.is_none_or(|s| card.access.as_str() == s)
    }
}

pub fn encode_survey_source_list_json(cat: &crate::SourceCatalog, tag_filter: Option<&str>) -> Result<(u64, Vec<u8>), String> {
    encode_filtered_source_list_json(cat, SurveySourceFilter { tag: tag_filter, ..Default::default() })
}

pub fn encode_filtered_source_list_json(
    cat: &crate::SourceCatalog, filter: SurveySourceFilter<'_>,
) -> Result<(u64, Vec<u8>), String> {
    filter.validate().map_err(str::to_owned)?;
    let mut rows = Vec::new();
    for card in cat.cards() {
        let terms = cat.terms(&card.source_key).ok_or("missing source terms")?;
        if filter.matches(card, terms) {
            rows.push(JsonValue::Object(source_fields(cat, card, terms)?));
        }
    }
    let count = rows.len() as u64;
    let bytes = json::encode_sorted(&JsonValue::Object(vec![
        ("catalog_epoch".into(), JsonValue::unsigned(cat.pin().epoch)),
        ("catalog_digest".into(), JsonValue::string(cat.pin().digest.to_hex())),
        ("count".into(), JsonValue::unsigned(count)), ("sources".into(), JsonValue::Array(rows)),
    ])).map_err(|e| format!("encode survey.source.list: {e}"))?;
    Ok((count, bytes))
}

fn source_fields(cat: &crate::SourceCatalog, c: &fpline_registry::SourceCard, terms: &fpline_registry::AccessTerms)
    -> Result<Vec<(String, JsonValue)>, String>
{
    let td = cat.terms_digest(&c.source_key).ok_or("missing source terms digest")?;
    Ok(vec![
        ("source_key".into(), JsonValue::string(&c.source_key)), ("publisher".into(), JsonValue::string(&c.publisher)),
        ("url_template".into(), JsonValue::string(&c.url_template)), ("content".into(), JsonValue::string(&c.content)),
        ("granularity".into(), JsonValue::string(&c.granularity)), ("format".into(), JsonValue::string(&c.format)),
        ("latency".into(), JsonValue::Object(vec![
            ("expected_seconds".into(), JsonValue::unsigned(c.latency.expected_seconds)),
            ("tolerance_seconds".into(), JsonValue::unsigned(c.latency.tolerance_seconds)),
        ])),
        ("access".into(), JsonValue::string(c.access.as_str())), ("access_terms".into(), JsonValue::string(&c.access_terms)),
        ("terms_valid".into(), JsonValue::Bool(terms.valid)),
        ("terms_digest".into(), JsonValue::string(td.to_hex())),
        ("licence_class".into(), JsonValue::string(terms.licence_class.as_str())),
        ("access_method".into(), JsonValue::string(terms.access_method.as_str())),
        ("feeds".into(), JsonValue::Array(c.feeds.iter().map(JsonValue::string).collect())),
        ("parser_ids".into(), JsonValue::Array(c.parser_ids.iter().map(JsonValue::string).collect())),
        ("tag".into(), JsonValue::string(&c.tag)), ("last_verified".into(), JsonValue::string(c.last_verified.as_str())),
    ])
}

pub fn encode_survey_source_show_json(cat: &crate::SourceCatalog, key: &str) -> Result<Option<(String, bool, Vec<u8>)>, String> {
    let Some(c) = cat.source(key) else { return Ok(None); };
    let terms = cat.terms(key).ok_or("missing source terms")?;
    let mut fields = source_fields(cat, c, terms)?;
    fields.push(("catalog_digest".into(), JsonValue::string(cat.pin().digest.to_hex())));
    fields.push(("catalog_epoch".into(), JsonValue::unsigned(cat.pin().epoch)));
    let bytes = json::encode_sorted(&JsonValue::Object(fields)).map_err(|e| format!("encode survey.source.show: {e}"))?;
    Ok(Some((c.access.as_str().to_owned(), terms.valid, bytes)))
}

/// Public part of Q-DATA-05. Only the dated, already published §46.4
/// observation is public. The §47.8 budget has no evidentiary weight.
/// Without a ledger cut this is a read of the current reference material.
pub fn encode_retention_summary_json(
    cat: &crate::SourceCatalog, source: &str, dataset: &str, cut: Option<i64>,
) -> Result<Option<Vec<u8>>, String> {
    let Some(card) = cat.source(source) else { return Ok(None) };
    if card.source_key != source || !source.starts_with("ebb.") || dataset == "ebb.ioc"
        || !dataset.starts_with("ebb.") || !card.feeds.iter().any(|f| f == dataset)
    {
        return Ok(None);
    }
    // Only a date is published, so require the entire UTC day to have elapsed.
    let observed = fpline_time::CivilDate::new(2026, 11, 27).map_err(|_| "invalid reference date")?;
    let gtn = source == "ebb.gtn" && dataset == "ebb.oac";
    let known = gtn && cut.is_none_or(|t| t.div_euclid(86_400) > observed.unix_days());
    let historical = if known {
        JsonValue::Object(vec![
            ("source".into(), JsonValue::string("plan §46.4")),
            ("observed_on".into(), JsonValue::string(observed.to_string())),
            ("first_observed".into(), JsonValue::string("2015-06-01")),
            ("last_sampled_success".into(), JsonValue::string("2016-01-01")),
            ("sampled_days".into(), JsonValue::Array(["2015-06-01", "2015-12-31", "2016-01-01"]
                .into_iter().map(JsonValue::string).collect())),
            ("dense_coverage_verified".into(), JsonValue::Bool(false)),
        ])
    } else { JsonValue::Null };
    let planning = if known {
        JsonValue::Object(vec![
            ("source".into(), JsonValue::string("plan §47.8")),
            ("first".into(), JsonValue::string("2015-06-01")),
            ("last".into(), JsonValue::string("2026-11-26")),
        ])
    } else { JsonValue::Null };
    let state = if known { "historical_observation" } else if gtn { "unknown" } else { "no_probes" };
    let summary = JsonValue::Object(vec![
        ("view".into(), JsonValue::string("summary")),
        ("state".into(), JsonValue::string(state)),
        ("coverage_unit".into(), JsonValue::string("gas_day")),
        ("floor".into(), JsonValue::string("unknown")),
        ("historical".into(), historical),
        ("planning_horizon".into(), planning),
        ("requested_span".into(), JsonValue::Null),
        ("observed_span".into(), JsonValue::Null),
        ("verified_intervals".into(), JsonValue::Array(vec![])),
        ("gaps".into(), JsonValue::Null),
        ("collection_enabled".into(), JsonValue::Bool(false)),
    ]);
    json::encode_sorted(&summary).map(Some).map_err(|e| format!("encode retention summary: {e}"))
}

#[cfg(test)]
mod retention_tests {
    use super::*;

    #[test]
    fn a_public_sample_never_fills_a_planning_horizon_or_an_earlier_cut() {
        let catalog = crate::SourceCatalog::embedded().unwrap();
        let summary = |key, dataset, cut| encode_retention_summary_json(&catalog, key, dataset, cut)
            .unwrap().map(|bytes| json::parse(&bytes).unwrap());
        let cut = fpline_time::CivilDate::new(2026, 11, 28).unwrap().unix_days() * 86_400;
        let known = summary("ebb.gtn", "ebb.oac", Some(cut)).unwrap();
        assert_eq!(known.get("state").unwrap().as_str(), Some("historical_observation"));
        assert_eq!(known.get("observed_span"), Some(&JsonValue::Null));
        assert_eq!(known.get("verified_intervals"), Some(&JsonValue::Array(vec![])));
        for v in [summary("ebb.gtn", "ebb.oac", Some(cut - 1)), summary("ebb.nbpl", "ebb.oac", None)] {
            let v = v.unwrap();
            assert_eq!(v.get("historical"), Some(&JsonValue::Null));
            assert_eq!(v.get("planning_horizon"), Some(&JsonValue::Null));
        }
        for (source, dataset) in [("ebb.gtn", "ebb.ioc"), ("ebb.gtn", "ebb.nonotice"),
            ("ebb.unknown", "ebb.oac"), ("ebb.viking", "sys.gas.2")] {
            assert!(summary(source, dataset, None).is_none());
        }
    }
}

// A catalogue can identify a blocker. Only admission of the actual derived
// artifact can decide publication across all inputs, scopes and conditions.
fn publication_status(terms: &fpline_registry::AccessTerms) -> &'static str {
    use fpline_registry::{AccessOperation, LicenceClass};
    if terms.licence_class == LicenceClass::L4 {
        "restricted"
    } else if !terms.valid {
        "terms_unresolved"
    } else if !terms.grants.iter().any(|g| g.operation == AccessOperation::Redistribute) {
        "no_redistribution_grant"
    } else {
        "requires_admission"
    }
}

#[allow(clippy::type_complexity)]
pub fn encode_survey_terms_show_json(cat: &crate::SourceCatalog, key: &str) -> Result<Option<(String, bool, usize, Vec<u8>)>, String> {
    let (Some(t), Some(td)) = (cat.terms(key), cat.terms_digest(key)) else { return Ok(None); };
    let bytes = json::encode_sorted(&JsonValue::Object(vec![
        ("source_key".into(), JsonValue::string(key)), ("terms_id".into(), JsonValue::string(&t.id)),
        ("catalog_digest".into(), JsonValue::string(cat.pin().digest.to_hex())),
        ("catalog_epoch".into(), JsonValue::unsigned(cat.pin().epoch)),
        ("attribution".into(), JsonValue::string(&t.attribution)),
        ("terms_digest".into(), JsonValue::string(td.to_hex())), ("licence_class".into(), JsonValue::string(t.licence_class.as_str())),
        ("artifact_scope".into(), JsonValue::string(&t.artifact_scope)), ("rights_holder".into(), JsonValue::string(&t.rights_holder)),
        ("terms_url".into(), JsonValue::string(&t.terms_url)), ("terms_sha256".into(), JsonValue::string(&t.terms_sha256)),
        ("licence_sha256".into(), JsonValue::string(&t.licence_sha256)), ("access_method".into(), JsonValue::string(t.access_method.as_str())),
        ("automated_access".into(), JsonValue::string(t.automated_access.as_str())), ("key_requirement".into(), JsonValue::string(t.key_requirement.as_str())),
        ("robots_agent".into(), JsonValue::string(&t.robots.agent)), ("robots_fetched_at".into(), JsonValue::string(t.robots.fetched_at.as_str())),
        ("robots_sha256".into(), JsonValue::string(&t.robots.sha256)),
        ("robots_disallow".into(), JsonValue::Array(t.robots.disallow.iter().map(JsonValue::string).collect())),
        ("grants_count".into(), JsonValue::unsigned(t.grants.len() as u64)),
        ("publication".into(), JsonValue::string(publication_status(t))),
        ("permission_refs".into(), JsonValue::Array(t.permission_refs.iter().map(JsonValue::string).collect())),
        ("owner_ruling_refs".into(), JsonValue::Array(t.owner_ruling_refs.iter().map(JsonValue::string).collect())),
        ("valid".into(), JsonValue::Bool(t.valid)),
    ])).map_err(|e| format!("encode survey.terms.show: {e}"))?;
    Ok(Some((t.id.clone(), t.valid, t.grants.len(), bytes)))
}

pub fn encode_link_check_plan_json(
    source_key: &str,
    catalog_digest: fpline_core::Digest,
    terms_digest: fpline_core::Digest,
    plan_fingerprint: fpline_core::Digest,
    entries: &[crate::DryRunLinkEntry],
) -> Result<Vec<u8>, String> {
    let ej: Vec<JsonValue> = entries.iter().map(|e| JsonValue::Object(vec![
        ("target".into(), JsonValue::string(e.target)), ("endpoint".into(), JsonValue::string(&e.endpoint)),
        ("attempt".into(), JsonValue::Bool(e.attempt)),
        ("admission_fingerprint".into(), e.admission_fingerprint.map_or(JsonValue::Null, |d| JsonValue::string(d.to_hex()))),
        ("refusal_code".into(), e.refusal_code.map_or(JsonValue::Null, |c| JsonValue::unsigned(u64::from(c)))),
        ("refusal_title".into(), e.refusal_title.as_deref().map_or(JsonValue::Null, JsonValue::string)),
    ])).collect();
    json::encode_sorted(&JsonValue::Object(vec![
        ("engine".into(), JsonValue::string("fpline-harvest::link_plan::LinkCheckPlan")),
        ("source_key".into(), JsonValue::string(source_key)),
        ("catalog_digest".into(), JsonValue::string(catalog_digest.to_hex())),
        ("terms_digest".into(), JsonValue::string(terms_digest.to_hex())),
        ("plan_fingerprint".into(), JsonValue::string(plan_fingerprint.to_hex())),
        ("entry_count".into(), JsonValue::unsigned(ej.len() as u64)), ("entries".into(), JsonValue::Array(ej)),
    ])).map_err(|e| format!("encode link_check_plan: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_catalogue_never_authorizes_publication_on_its_own() {
        let fixture = include_str!("../../../fixtures/golden/registry/source_schema/input.toml");
        let registry = fpline_registry::Registry::load("sources", fixture).unwrap();
        let fpline_registry::Rows::SourceSchema { access_terms, .. } = registry.rows() else {
            panic!("source schema expected");
        };
        let mut policy = access_terms[0].clone();
        assert_eq!(publication_status(&policy), "no_redistribution_grant");
        policy.grants[0].operation = fpline_registry::AccessOperation::Redistribute;
        assert_eq!(publication_status(&policy), "requires_admission");
        policy.valid = false;
        assert_eq!(publication_status(&policy), "terms_unresolved");
        policy.licence_class = fpline_registry::LicenceClass::L4;
        assert_eq!(publication_status(&policy), "restricted");
    }

    #[test]
    fn parses_plan_and_infers_host_from_endpoint() {
        let raw = br#"{"items":[{"request_id":"r1","source_key":"ferc.rss","endpoint":"https://ferc.gov/feed","host_class":"elibrary","terms_resolved":true,"terms_reviewed_at_unix":1750000000}]}"#;
        let (hosts, items) = parse_harvest_plan_json(raw).expect("valid plan");
        assert_eq!(hosts.len(), 1);
        assert_eq!(hosts[0].host, "ferc.gov");
        assert_eq!(hosts[0].class, HostClass::ELibrary);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].endpoint, "https://ferc.gov/feed");
    }

    #[test]
    fn rejects_non_array_hosts_and_u32_overflow() {
        assert!(parse_harvest_plan_json(br#"{"hosts":{},"items":[]}"#).is_err());
        assert!(
            parse_harvest_plan_json(
                br#"{"hosts":[{"host":"ferc.gov","initial_backoff_seconds":4294967296}],"items":[]}"#
            )
            .is_err()
        );
    }
}
