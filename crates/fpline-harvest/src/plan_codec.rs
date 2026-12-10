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
    let payload_val = JsonValue::Object(vec![
        ("request_id".into(), JsonValue::string(request_id)),
        ("source_key".into(), JsonValue::string(source_key)),
        ("feed".into(), JsonValue::string(feed)),
        ("endpoint".into(), JsonValue::string(canon_endpoint)),
    ]);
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

#[cfg(test)]
mod tests {
    use super::*;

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
