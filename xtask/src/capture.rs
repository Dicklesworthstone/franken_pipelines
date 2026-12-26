//! BD-232 week-1 bootstrap capture (`xtask capture`): std-only fixed allow-list capture,
//! manual terms & robots enforcement, hard per-host budgets & deterministic backoff,
//! digest-pinned external HTTPS client (`curl`), append-only hash-chained `fpline.capturelog/1`,
//! immutable SHA-256 object store, fence/drain/freeze handoff, and loopback-only fixture server.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::hash::{blake3, is_valid_blake3_digest, is_valid_sha256_digest, sha256};
use crate::json as json_lite;
use crate::toml_lite;

static TMP_FILE_SEQ: AtomicU64 = AtomicU64::new(0);

fn build_curl_command(canonical_path: &str) -> Result<Command, String> {
    let mut command = match canonical_path {
        "/usr/bin/curl" => Ok(Command::new("/usr/bin/curl")),
        "/opt/homebrew/bin/curl" => Ok(Command::new("/opt/homebrew/bin/curl")),
        "/usr/local/bin/curl" => Ok(Command::new("/usr/local/bin/curl")),
        other => Err(format!(
            "client_path_not_allowlisted: `{other}` is outside the fixed canonical curl allow-list"
        )),
    }?;
    // Keep this first: an ambient .curlrc can add URLs, credentials or retries.
    command.arg("--disable");
    Ok(command)
}

#[cfg(unix)]
fn exit_signal(status: &std::process::ExitStatus) -> Option<i32> {
    use std::os::unix::process::ExitStatusExt;
    status.signal()
}

#[cfg(not(unix))]
fn exit_signal(_status: &std::process::ExitStatus) -> Option<i32> {
    None
}

fn opt_i32_json(v: Option<i32>) -> String {
    v.map_or_else(|| "null".to_owned(), |n| n.to_string())
}

pub(crate) const CAPTURELOG_SCHEMA: &str = "fpline.capturelog/1";
const TERMS_MAX_AGE_SECS: i64 = 90 * 86_400;
const PAUSE_AFTER_SIX_FAILURES_SECS: u64 = 24 * 3_600;
const MAX_CONSECUTIVE_FAILURES: u32 = 6;

// Owner decisions of 2026-12-26 (BD-232). eLibrary serves a file only to a POST with a JSON body, so a feed may
// pin one exact body; and EIA's storage CSV answers 302 to a weekly signed URL, so a feed may name the one
// redirect target it follows. Both stay inside the hashed manifest.
const POST_CONTENT_TYPE: &str = "application/json";
const MAX_POST_BODY_BYTES: usize = 1_024;
const MAX_REDIRECT_HOP_URL_BYTES: usize = 4_096;
const OUTCOME_REDIRECT_HOP: &str = "skipped{redirect_hop}";

const REFUSAL_TERMS_UNRESOLVED: u16 = 340;
const REFUSAL_ROBOTS_DISALLOWED: u16 = 341;
const REFUSAL_ACCESS_CONTROL: u16 = 342;
const REFUSAL_RESTRICTED_CLASS: u16 = 343;
const REFUSAL_HOST_BUDGET_EXCEEDED: u16 = 345;

// ============================================================================
// UTC RFC 3339 Timestamp Utilities (pure std Rust, Howard Hinnant civil calendar)
// ============================================================================

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + u64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + (doe as i64) - 719_468
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year, m as u32, d as u32)
}

pub(crate) fn parse_rfc3339_utc_secs(s: &str) -> Result<i64, String> {
    let b = s.as_bytes();
    if b.len() < 20 || !s.ends_with('Z') {
        return Err(format!("invalid UTC RFC 3339 timestamp `{s}`"));
    }
    if b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' {
        return Err(format!("invalid UTC RFC 3339 separators in `{s}`"));
    }
    let year: i64 = s[0..4]
        .parse()
        .map_err(|_| format!("invalid year in `{s}`"))?;
    let month: u32 = s[5..7]
        .parse()
        .map_err(|_| format!("invalid month in `{s}`"))?;
    let day: u32 = s[8..10]
        .parse()
        .map_err(|_| format!("invalid day in `{s}`"))?;
    let hour: i64 = s[11..13]
        .parse()
        .map_err(|_| format!("invalid hour in `{s}`"))?;
    let min: i64 = s[14..16]
        .parse()
        .map_err(|_| format!("invalid minute in `{s}`"))?;
    let sec: i64 = s[17..19]
        .parse()
        .map_err(|_| format!("invalid second in `{s}`"))?;
    let is_leap = (year.rem_euclid(4) == 0 && year.rem_euclid(100) != 0) || year.rem_euclid(400) == 0;
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => if is_leap { 29 } else { 28 },
        _ => 0,
    };
    if !(1..=12).contains(&month)
        || max_day == 0
        || !(1..=max_day).contains(&day)
        || !(0..=23).contains(&hour)
        || !(0..=59).contains(&min)
        || !(0..=60).contains(&sec)
    {
        return Err(format!("out-of-range calendar field in `{s}`"));
    }
    let tail = &s[19..s.len() - 1];
    if !tail.is_empty() {
        let Some(frac) = tail.strip_prefix('.') else {
            return Err(format!("invalid fractional tail in `{s}`"));
        };
        if frac.is_empty() || frac.len() > 9 || !frac.bytes().all(|c| c.is_ascii_digit()) {
            return Err(format!("invalid fractional seconds in `{s}`"));
        }
    }
    let days = days_from_civil(year, month, day);
    Ok(days * 86_400 + hour * 3_600 + min * 60 + sec.min(59))
}

pub(crate) fn format_rfc3339_utc_secs(epoch_secs: i64) -> String {
    let days = epoch_secs.div_euclid(86_400);
    let rem = epoch_secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = rem / 3_600;
    let min = (rem % 3_600) / 60;
    let sec = rem % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:{sec:02}Z")
}

fn now_utc_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

fn is_safe_identifier(s: &str) -> bool {
    !s.is_empty()
        && !s.contains("..")
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

// ============================================================================
// URL parsing & validation (std-only)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParsedUrl {
    pub(crate) scheme: String,
    pub(crate) host: String,
    pub(crate) port: Option<u16>,
    pub(crate) path_and_query: String,
    pub(crate) path: String,
    pub(crate) query: Option<String>,
}

pub(crate) fn parse_url(raw: &str) -> Result<ParsedUrl, String> {
    let Some((scheme_raw, rest)) = raw.split_once("://") else {
        return Err(format!("url missing scheme: `{raw}`"));
    };
    let scheme = scheme_raw.to_ascii_lowercase();
    if scheme != "https" && scheme != "http" {
        return Err(format!("unsupported url scheme `{scheme}`"));
    }
    if rest.contains('#') {
        return Err("url fragments are not allowed in capture endpoints".to_owned());
    }
    let (authority, path_and_query) = match rest.find('/') {
        Some(idx) => (&rest[..idx], rest[idx..].to_owned()),
        None => (rest, "/".to_owned()),
    };
    if authority.is_empty() || authority.contains('@') {
        return Err("url authority must be host[:port] with no embedded credentials".to_owned());
    }
    let (host_raw, port) = match authority.rsplit_once(':') {
        Some((h, p_str)) if !h.contains(']') => {
            let p = p_str
                .parse::<u16>()
                .map_err(|_| format!("invalid port in url `{raw}`"))?;
            (h, Some(p))
        }
        _ => (authority, None),
    };
    let host = host_raw.to_ascii_lowercase();
    if host.is_empty() {
        return Err(format!("empty host in url `{raw}`"));
    }
    let (path, query) = match path_and_query.split_once('?') {
        Some((p, q)) => (p.to_owned(), Some(q.to_owned())),
        None => (path_and_query.clone(), None),
    };
    Ok(ParsedUrl {
        scheme,
        host,
        port,
        path_and_query,
        path,
        query,
    })
}

fn is_keyed_url(url: &ParsedUrl) -> bool {
    if url.host == "api.data.ferc.gov" || url.host == "api.eia.gov" {
        return true;
    }
    if let Some(q) = &url.query {
        let lower = q.to_ascii_lowercase();
        for pat in ["api_key=", "apikey=", "key=", "token=", "access_token="] {
            if lower.contains(pat) {
                return true;
            }
        }
    }
    false
}

fn is_ebb_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    h.contains("ebb.")
        || h.contains(".ebb.")
        || h.contains("tcplus.com")
        || h.contains("gasquest")
        || h.contains("trellis")
        || h.contains("informationalpostings")
        || h.contains("pipeline-ebb")
}

// ============================================================================
// Manifest (`feeds.toml`) & Client Pin Identity (BDF-034)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ClientPin {
    pub(crate) name: String,
    pub(crate) canonical_path: String,
    pub(crate) expected_version: String,
    pub(crate) executable_sha256: String,
    pub(crate) executable_blake3: String,
    pub(crate) user_agent: String,
    pub(crate) profile_id: String,
    pub(crate) profile_sha256: String,
    pub(crate) allowed_schemes: Vec<String>,
    pub(crate) allowed_hosts: Vec<String>,
    pub(crate) connect_timeout_secs: u64,
    pub(crate) max_time_secs: u64,
    pub(crate) max_bytes: u64,
    pub(crate) follow_redirects: bool,
    pub(crate) accept_encoding: String,
    pub(crate) loopback_test_only: bool,
}

impl ClientPin {
    /// Computes canonical SHA-256 over the invocation profile parameters so any drift
    /// in flags, timeouts, transfer cap, redirect posture, schemes, or host scope is detected.
    pub(crate) fn compute_profile_sha256(&self) -> String {
        let mut schemes = self.allowed_schemes.clone();
        schemes.sort();
        let mut hosts = self.allowed_hosts.clone();
        hosts.sort();
        let canonical = format!(
            "profile_v1\nname={}\nprofile_id={}\nuser_agent={}\nallowed_schemes={}\nallowed_hosts={}\nconnect_timeout_secs={}\nmax_time_secs={}\nmax_bytes={}\nfollow_redirects={}\naccept_encoding={}\nloopback_test_only={}\n",
            self.name,
            self.profile_id,
            self.user_agent,
            schemes.join(","),
            hosts.join(","),
            self.connect_timeout_secs,
            self.max_time_secs,
            self.max_bytes,
            self.follow_redirects,
            self.accept_encoding,
            self.loopback_test_only,
        );
        sha256::prefixed_digest(canonical.as_bytes())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BudgetWindow {
    Day,
    Week,
    Total,
}

impl BudgetWindow {
    fn parse(s: &str) -> Result<Self, String> {
        match s {
            "day" => Ok(Self::Day),
            "week" => Ok(Self::Week),
            "total" => Ok(Self::Total),
            other => Err(format!("invalid budget window `{other}` (expected day|week|total)")),
        }
    }

    fn bucket(self, epoch_secs: i64) -> i64 {
        match self {
            Self::Day => epoch_secs.div_euclid(86_400),
            // Monday-aligned UTC week bucket (1970-01-01 was Thursday -> +3 days aligns Monday).
            Self::Week => (epoch_secs.div_euclid(86_400) + 3).div_euclid(7),
            Self::Total => 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HostBudget {
    pub(crate) host: String,
    pub(crate) host_class: String,
    pub(crate) max_rate_millihz: u32,
    pub(crate) burst: u32,
    pub(crate) window: BudgetWindow,
    pub(crate) window_cap: u32,
    pub(crate) backoff_w0_secs: u64,
    pub(crate) backoff_wmax_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FeedSpec {
    pub(crate) id: String,
    pub(crate) host: String,
    pub(crate) url: String,
    pub(crate) cadence: String,
    pub(crate) conditional_get: bool,
    pub(crate) expected_bytes: Option<u64>,
    pub(crate) max_retries: u32,
    /// The exact JSON body of a pinned POST. Only a `once` feed with no conditional GET and a pinned size may
    /// carry one; every other feed is a GET.
    pub(crate) post_body: Option<String>,
    /// The one redirect this feed may follow: `<scheme>://<host><path>` on the feed's own host, which the
    /// `Location` must equal up to a non-empty query. No other redirect is ever followed.
    pub(crate) redirect_hop: Option<String>,
}

impl FeedSpec {
    pub(crate) fn method(&self) -> &'static str {
        if self.post_body.is_some() { "POST" } else { "GET" }
    }
}

/// True when `location` is `hop_base` followed by `?` and a non-empty query of visible ASCII, within the length
/// cap, with no fragment and no key-like parameter. A longer path, another host or port, or no query is refused.
pub(crate) fn is_allowed_redirect_hop(hop_base: &str, location: &str) -> bool {
    let Some(query) = location.strip_prefix(hop_base).and_then(|rest| rest.strip_prefix('?')) else {
        return false;
    };
    !query.is_empty()
        && location.len() <= MAX_REDIRECT_HOP_URL_BYTES
        && location.bytes().all(|b| b.is_ascii_graphic())
        && parse_url(location).is_ok_and(|url| !is_keyed_url(&url))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CaptureManifest {
    pub(crate) schema: i64,
    pub(crate) manifest_sha256: String,
    pub(crate) client: ClientPin,
    pub(crate) host_budgets: BTreeMap<String, HostBudget>,
    pub(crate) feeds: BTreeMap<String, FeedSpec>,
}

fn class_rate_ceiling(host_class: &str) -> Result<(u32, u32), String> {
    // §47.4 ceilings: (max_rate_millihz, max_burst)
    match host_class {
        "federal_bulk" | "cer_bulk" => Ok((500, 2)),
        "elibrary_json" => Ok((200, 2)),
        "eia" => Ok((1_000, 5)),
        other => Err(format!(
            "unsupported host_class `{other}` (expected federal_bulk|cer_bulk|elibrary_json|eia)"
        )),
    }
}

fn req_str<'a>(
    tbl: &'a BTreeMap<String, toml_lite::Value>,
    key: &str,
    ctx: &str,
) -> Result<&'a str, String> {
    tbl.get(key)
        .and_then(toml_lite::Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("{ctx}: missing non-empty string `{key}`"))
}

fn req_i64(
    tbl: &BTreeMap<String, toml_lite::Value>,
    key: &str,
    ctx: &str,
) -> Result<i64, String> {
    tbl.get(key)
        .and_then(toml_lite::Value::as_i64)
        .ok_or_else(|| format!("{ctx}: missing integer `{key}`"))
}

fn req_bool(
    tbl: &BTreeMap<String, toml_lite::Value>,
    key: &str,
    ctx: &str,
) -> Result<bool, String> {
    tbl.get(key)
        .and_then(toml_lite::Value::as_bool)
        .ok_or_else(|| format!("{ctx}: missing bool `{key}`"))
}

fn req_str_array(
    tbl: &BTreeMap<String, toml_lite::Value>,
    key: &str,
    ctx: &str,
) -> Result<Vec<String>, String> {
    let arr = tbl
        .get(key)
        .and_then(toml_lite::Value::as_array)
        .ok_or_else(|| format!("{ctx}: missing array `{key}`"))?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let s = item
            .as_str()
            .ok_or_else(|| format!("{ctx}: `{key}` must contain strings"))?;
        out.push(s.to_owned());
    }
    Ok(out)
}

pub(crate) fn parse_manifest_bytes(raw: &[u8], file_label: &str) -> Result<CaptureManifest, String> {
    let manifest_sha256 = sha256::prefixed_digest(raw);
    let raw_str = std::str::from_utf8(raw)
        .map_err(|_| format!("capture_manifest_utf8 ({file_label}): invalid UTF-8"))?;
    let doc = toml_lite::parse(raw_str)
        .map_err(|e| format!("capture_manifest_parse ({file_label}): {e}"))?;

    let schema = req_i64(&doc.root, "schema", file_label)?;
    if schema != 1 {
        return Err(format!(
            "capture_manifest_schema ({file_label}): expected schema = 1, found {schema}"
        ));
    }

    let client_tbl = doc
        .root
        .get("client")
        .and_then(toml_lite::Value::as_table)
        .ok_or_else(|| format!("capture_manifest_client ({file_label}): missing `[client]` table"))?;

    let client = ClientPin {
        name: req_str(client_tbl, "name", "[client]")?.to_owned(),
        canonical_path: req_str(client_tbl, "canonical_path", "[client]")?.to_owned(),
        expected_version: req_str(client_tbl, "expected_version", "[client]")?.to_owned(),
        executable_sha256: req_str(client_tbl, "executable_sha256", "[client]")?.to_owned(),
        executable_blake3: req_str(client_tbl, "executable_blake3", "[client]")?.to_owned(),
        user_agent: req_str(client_tbl, "user_agent", "[client]")?.to_owned(),
        profile_id: req_str(client_tbl, "profile_id", "[client]")?.to_owned(),
        profile_sha256: req_str(client_tbl, "profile_sha256", "[client]")?.to_owned(),
        allowed_schemes: req_str_array(client_tbl, "allowed_schemes", "[client]")?,
        allowed_hosts: req_str_array(client_tbl, "allowed_hosts", "[client]")?,
        connect_timeout_secs: u64::try_from(req_i64(client_tbl, "connect_timeout_secs", "[client]")?)
            .map_err(|_| "[client]: connect_timeout_secs must be positive".to_owned())?,
        max_time_secs: u64::try_from(req_i64(client_tbl, "max_time_secs", "[client]")?)
            .map_err(|_| "[client]: max_time_secs must be positive".to_owned())?,
        max_bytes: u64::try_from(req_i64(client_tbl, "max_bytes", "[client]")?)
            .map_err(|_| "[client]: max_bytes must be positive".to_owned())?,
        follow_redirects: req_bool(client_tbl, "follow_redirects", "[client]")?,
        accept_encoding: req_str(client_tbl, "accept_encoding", "[client]")?.to_owned(),
        loopback_test_only: client_tbl
            .get("loopback_test_only")
            .and_then(toml_lite::Value::as_bool)
            .unwrap_or(false),
    };

    // Parse [[host_budget]]
    let hb_arr = doc
        .root
        .get("host_budget")
        .and_then(toml_lite::Value::as_array)
        .ok_or_else(|| format!("capture_manifest ({file_label}): missing `[[host_budget]]`"))?;
    let mut host_budgets = BTreeMap::new();
    for entry in hb_arr {
        let tbl = entry
            .as_table()
            .ok_or_else(|| "[[host_budget]] entry must be a table".to_owned())?;
        let host = req_str(tbl, "host", "[[host_budget]]")?.to_ascii_lowercase();
        let host_class = req_str(tbl, "host_class", "[[host_budget]]")?.to_owned();
        let (max_r, max_b) = class_rate_ceiling(&host_class)?;
        let max_rate_millihz = u32::try_from(req_i64(tbl, "max_rate_millihz", "[[host_budget]]")?)
            .map_err(|_| "[[host_budget]]: invalid max_rate_millihz".to_owned())?;
        let burst = u32::try_from(req_i64(tbl, "burst", "[[host_budget]]")?)
            .map_err(|_| "[[host_budget]]: invalid burst".to_owned())?;
        if max_rate_millihz == 0 || max_rate_millihz > max_r {
            return Err(format!(
                "capture_manifest_budget ({file_label}): host `{host}` rate {max_rate_millihz} mHz exceeds §47.4 ceiling {max_r} mHz for class `{host_class}`"
            ));
        }
        if burst == 0 || burst > max_b {
            return Err(format!(
                "capture_manifest_budget ({file_label}): host `{host}` burst {burst} exceeds §47.4 ceiling {max_b} for class `{host_class}`"
            ));
        }
        let window = BudgetWindow::parse(req_str(tbl, "window", "[[host_budget]]")?)?;
        let window_cap = u32::try_from(req_i64(tbl, "window_cap", "[[host_budget]]")?)
            .map_err(|_| "[[host_budget]]: invalid window_cap".to_owned())?;
        if window_cap == 0 {
            return Err(format!(
                "capture_manifest_budget ({file_label}): host `{host}` window_cap must be > 0"
            ));
        }
        let backoff_w0_secs = tbl
            .get("backoff_w0_secs")
            .and_then(toml_lite::Value::as_i64)
            .map(u64::try_from)
            .transpose()
            .map_err(|_| "[[host_budget]]: invalid backoff_w0_secs".to_owned())?
            .unwrap_or(5);
        let backoff_wmax_secs = tbl
            .get("backoff_wmax_secs")
            .and_then(toml_lite::Value::as_i64)
            .map(u64::try_from)
            .transpose()
            .map_err(|_| "[[host_budget]]: invalid backoff_wmax_secs".to_owned())?
            .unwrap_or(3_600);
        if host_budgets.contains_key(&host) {
            return Err(format!(
                "capture_manifest_duplicate_host ({file_label}): duplicate host_budget `{host}`"
            ));
        }
        host_budgets.insert(
            host.clone(),
            HostBudget {
                host,
                host_class,
                max_rate_millihz,
                burst,
                window,
                window_cap,
                backoff_w0_secs,
                backoff_wmax_secs,
            },
        );
    }

    // Parse [[feed]]
    let feed_arr = doc
        .root
        .get("feed")
        .and_then(toml_lite::Value::as_array)
        .ok_or_else(|| format!("capture_manifest ({file_label}): missing `[[feed]]`"))?;
    let mut feeds = BTreeMap::new();
    for entry in feed_arr {
        let tbl = entry
            .as_table()
            .ok_or_else(|| "[[feed]] entry must be a table".to_owned())?;
        let id = req_str(tbl, "id", "[[feed]]")?.to_owned();
        if !is_safe_identifier(&id) {
            return Err(format!(
                "capture_manifest_feed_id ({file_label}): unsafe feed id `{id}`"
            ));
        }
        let host = req_str(tbl, "host", "[[feed]]")?.to_ascii_lowercase();
        let url = req_str(tbl, "url", "[[feed]]")?.to_owned();
        let parsed = parse_url(&url)?;
        if parsed.host != host {
            return Err(format!(
                "capture_manifest_feed_host ({file_label}): feed `{id}` url host `{}` != declared host `{host}`",
                parsed.host
            ));
        }
        if is_ebb_host(&host) {
            return Err(format!(
                "capture_manifest_ebb_forbidden ({file_label}): EBB host `{host}` is forbidden by OPEN-EBB-HARVEST"
            ));
        }
        if is_keyed_url(&parsed) {
            return Err(format!(
                "capture_manifest_keyed_forbidden ({file_label}): keyed endpoint `{url}` is forbidden by OPEN-DATA-KEY"
            ));
        }
        if !host_budgets.contains_key(&host) {
            return Err(format!(
                "capture_manifest_missing_budget ({file_label}): feed `{id}` references host `{host}` without [[host_budget]]"
            ));
        }
        if !client.loopback_test_only && (host == "127.0.0.1" || host == "localhost" || parsed.scheme != "https") {
            return Err(format!(
                "capture_manifest_non_https ({file_label}): production feed `{id}` must use https and non-loopback host"
            ));
        }
        if client.loopback_test_only && host != "127.0.0.1" {
            return Err(format!(
                "capture_manifest_loopback_only ({file_label}): loopback test profile feed `{id}` may only target 127.0.0.1"
            ));
        }
        let cadence = req_str(tbl, "cadence", "[[feed]]")?.to_owned();
        if !matches!(cadence.as_str(), "daily" | "weekly" | "once") {
            return Err(format!(
                "capture_manifest_cadence ({file_label}): feed `{id}` cadence `{cadence}` must be daily|weekly|once"
            ));
        }
        let conditional_get = tbl
            .get("conditional_get")
            .and_then(toml_lite::Value::as_bool)
            .unwrap_or(true);
        let expected_bytes = match tbl.get("expected_bytes") {
            None => None,
            Some(v) => {
                let n = v
                    .as_i64()
                    .and_then(|x| u64::try_from(x).ok())
                    .ok_or_else(|| format!("[[feed]] `{id}`: invalid expected_bytes"))?;
                Some(n)
            }
        };
        let max_retries = tbl
            .get("max_retries")
            .and_then(toml_lite::Value::as_i64)
            .and_then(|x| u32::try_from(x).ok())
            .unwrap_or(3);
        let has_post_field = ["post_body", "post_body_sha256", "post_content_type"]
            .iter()
            .any(|&k| tbl.get(k).is_some());
        let post_body = match tbl.get("method").map(|v| v.as_str()) {
            None | Some(Some("GET")) => {
                if has_post_field {
                    return Err(format!(
                        "capture_manifest_post ({file_label}): GET feed `{id}` declares a request body"
                    ));
                }
                None
            }
            Some(Some("POST")) => {
                let body = req_str(tbl, "post_body", "[[feed]]")?;
                let body_sha256 = req_str(tbl, "post_body_sha256", "[[feed]]")?;
                let content_type = req_str(tbl, "post_content_type", "[[feed]]")?;
                let refuse = |why: &str| {
                    Err(format!("capture_manifest_post ({file_label}): POST feed `{id}` {why}"))
                };
                if content_type != POST_CONTENT_TYPE {
                    return refuse("must send application/json");
                }
                if body.is_empty() || body.len() > MAX_POST_BODY_BYTES
                    || !body.bytes().all(|b| (0x20..=0x7e).contains(&b)) || body.starts_with('@')
                {
                    return refuse("needs a body of 1 to 1,024 printable ASCII bytes not starting with `@`");
                }
                if sha256::prefixed_digest(body.as_bytes()) != body_sha256 {
                    return refuse("post_body_sha256 does not match post_body");
                }
                if cadence != "once" || conditional_get || expected_bytes.is_none() || parsed.query.is_some() {
                    return refuse("must be cadence once, conditional_get = false, a pinned expected_bytes and no query");
                }
                Some(body.to_owned())
            }
            _ => {
                return Err(format!(
                    "capture_manifest_method ({file_label}): feed `{id}` method must be GET or POST"
                ));
            }
        };
        let redirect_hop = match tbl.get("redirect_hop") {
            None => None,
            Some(v) => {
                let hop = v
                    .as_str()
                    .ok_or_else(|| format!("[[feed]] `{id}`: redirect_hop must be a string"))?;
                let hop_url = parse_url(hop)?;
                if post_body.is_some() || hop_url.scheme != parsed.scheme || hop_url.host != host
                    || hop_url.port != parsed.port || hop_url.query.is_some() || hop_url.path == parsed.path
                    || hop.len() >= MAX_REDIRECT_HOP_URL_BYTES
                {
                    return Err(format!(
                        "capture_manifest_redirect_hop ({file_label}): feed `{id}` may name one GET hop on its own \
                         scheme, host and port, to another path, with no query"
                    ));
                }
                Some(hop.to_owned())
            }
        };
        if feeds.contains_key(&id) {
            return Err(format!(
                "capture_manifest_duplicate_feed ({file_label}): duplicate feed id `{id}`"
            ));
        }
        feeds.insert(
            id.clone(),
            FeedSpec {
                id,
                host,
                url,
                cadence,
                conditional_get,
                expected_bytes,
                max_retries,
                post_body,
                redirect_hop,
            },
        );
    }

    if feeds.is_empty() {
        return Err(format!(
            "capture_manifest_empty ({file_label}): manifest must declare at least one [[feed]]"
        ));
    }

    Ok(CaptureManifest {
        schema,
        manifest_sha256,
        client,
        host_budgets,
        feeds,
    })
}

/// Verifies client invocation profile invariants (without requiring local OS binary check).
pub(crate) fn verify_client_profile(client: &ClientPin) -> Result<(), String> {
    if !Path::new(&client.canonical_path).is_absolute() {
        return Err("client_profile_drift: canonical_path must be an absolute path".to_owned());
    }
    if !is_valid_sha256_digest(&client.executable_sha256) {
        return Err("client_profile_drift: executable_sha256 must be `sha256:<64 hex>`".to_owned());
    }
    if !is_valid_blake3_digest(&client.executable_blake3) {
        return Err("client_profile_drift: executable_blake3 must be `blake3:<64 hex>`".to_owned());
    }
    if !is_valid_sha256_digest(&client.profile_sha256) {
        return Err("client_profile_drift: profile_sha256 must be `sha256:<64 hex>`".to_owned());
    }
    if client.follow_redirects {
        return Err("client_profile_drift: follow_redirects must be false (BD-232 forbids automatic redirects)".to_owned());
    }
    if client.accept_encoding != "identity" {
        return Err("client_profile_drift: accept_encoding must be `identity`".to_owned());
    }
    if client.connect_timeout_secs == 0 || client.max_time_secs == 0 || client.max_bytes == 0 {
        return Err("client_profile_drift: timeouts and max_bytes must be finite and > 0".to_owned());
    }
    if !client.loopback_test_only {
        if client.allowed_schemes != ["https"] {
            return Err("client_profile_drift: production client must restrict allowed_schemes to [\"https\"]".to_owned());
        }
        if client
            .allowed_hosts
            .iter()
            .any(|h| h == "127.0.0.1" || h == "localhost")
        {
            return Err("client_profile_drift: loopback host forbidden in production client profile".to_owned());
        }
    } else if client.allowed_hosts != ["127.0.0.1"] {
        return Err("client_profile_drift: loopback test profile must restrict allowed_hosts to [\"127.0.0.1\"]".to_owned());
    }

    let computed = client.compute_profile_sha256();
    if computed != client.profile_sha256 {
        return Err(format!(
            "client_profile_drift: profile_sha256 mismatch (pinned={}, computed={computed})",
            client.profile_sha256
        ));
    }
    Ok(())
}

/// Full pre-invocation verification of the pinned external HTTPS client binary (BDF-034):
/// checks invocation profile digest, executable existence, SHA-256 + BLAKE3 binary digests
/// (catches both pin mismatches AND same-version substituted binaries!), and `--version` banner.
pub(crate) fn verify_client_executable(client: &ClientPin) -> Result<String, String> {
    verify_client_profile(client)?;

    let path = Path::new(&client.canonical_path);
    let bin_bytes = fs::read(path).map_err(|e| {
        format!(
            "client_pin_mismatch: cannot read pinned client `{}`: {e}",
            client.canonical_path
        )
    })?;
    let actual_sha256 = sha256::prefixed_digest(&bin_bytes);
    if actual_sha256 != client.executable_sha256 {
        return Err(format!(
            "client_pin_mismatch (executable_sha256): executable sha256 mismatch for `{}` (pinned={}, observed={actual_sha256})",
            client.canonical_path, client.executable_sha256
        ));
    }
    let actual_blake3 = blake3::prefixed_digest(&bin_bytes);
    if actual_blake3 != client.executable_blake3 {
        return Err(format!(
            "client_pin_mismatch (executable_blake3): executable blake3 mismatch for `{}` (pinned={}, observed={actual_blake3})",
            client.canonical_path, client.executable_blake3
        ));
    }

    let out = build_curl_command(&client.canonical_path)?
        .arg("--version")
        .output()
        .map_err(|e| format!("client_version_mismatch: failed to query `--version`: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "client_version_mismatch: `{}` --version exited {:?}",
            client.canonical_path,
            out.status.code()
        ));
    }
    let version_line = String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_owned();
    if !version_matches(&version_line, &client.expected_version) {
        return Err(format!(
            "client_version_mismatch: version banner mismatch (expected prefix `{}`, observed `{version_line}`)",
            client.expected_version
        ));
    }
    Ok(version_line)
}

fn version_matches(actual: &str, expected: &str) -> bool {
    actual.strip_prefix(expected).is_some_and(|tail| {
        tail.is_empty() || tail.starts_with(char::is_whitespace)
    })
}

// ============================================================================
// Manual Terms Readings (`xtask/capture/terms/<host>.toml`)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TermsReading {
    pub(crate) host: String,
    pub(crate) terms_file_sha256: String,
    pub(crate) reader_role: String,
    pub(crate) read_at: String,
    pub(crate) read_at_epoch: i64,
    pub(crate) terms_url: String,
    pub(crate) terms_sha256: String,
    pub(crate) robots_sha256: String,
    pub(crate) client_string: String,
    pub(crate) robots_disallow: Vec<String>,
    pub(crate) automated_access: String,
    pub(crate) licence_class: String,
    pub(crate) requires_key: bool,
    pub(crate) is_ebb: bool,
    pub(crate) fixture: bool,
}

pub(crate) fn load_terms_reading(terms_dir: &Path, host: &str) -> Result<TermsReading, String> {
    if !is_safe_identifier(host) {
        return Err(format!("terms_invalid_host: unsafe host `{host}`"));
    }
    let path = terms_dir.join(format!("{host}.toml"));
    let label = path.display().to_string();
    let bytes = fs::read(&path)
        .map_err(|_| format!("terms_missing ({label}): no manual terms reading for `{host}`"))?;
    parse_terms_bytes(&bytes, host, &label)
}

pub(crate) fn parse_terms_bytes(
    raw: &[u8],
    expected_host: &str,
    file_label: &str,
) -> Result<TermsReading, String> {
    let terms_file_sha256 = sha256::prefixed_digest(raw);
    let raw_str = std::str::from_utf8(raw)
        .map_err(|_| format!("terms_utf8 ({file_label}): invalid UTF-8"))?;
    let doc = toml_lite::parse(raw_str)
        .map_err(|e| format!("terms_parse ({file_label}): {e}"))?;
    let schema = req_i64(&doc.root, "schema", file_label)?;
    if schema != 1 {
        return Err(format!(
            "terms_schema ({file_label}): expected schema = 1, found {schema}"
        ));
    }
    let host = req_str(&doc.root, "host", file_label)?.to_ascii_lowercase();
    if host != expected_host.to_ascii_lowercase() {
        return Err(format!(
            "terms_host_mismatch ({file_label}): file host `{host}` != `{expected_host}`"
        ));
    }
    let reader_role = req_str(&doc.root, "reader_role", file_label)?.to_owned();
    let read_at = req_str(&doc.root, "read_at", file_label)?.to_owned();
    let read_at_epoch = parse_rfc3339_utc_secs(&read_at)?;
    let terms_url = req_str(&doc.root, "terms_url", file_label)?.to_owned();
    let terms_sha256 = doc
        .root
        .get("terms_sha256")
        .and_then(toml_lite::Value::as_str)
        .unwrap_or("")
        .to_owned();
    let robots_sha256 = doc
        .root
        .get("robots_sha256")
        .and_then(toml_lite::Value::as_str)
        .unwrap_or("")
        .to_owned();
    let client_string = req_str(&doc.root, "client_string", file_label)?.to_owned();
    let robots_disallow = req_str_array(&doc.root, "robots_disallow", file_label)?;
    let automated_access = req_str(&doc.root, "automated_access", file_label)?.to_owned();
    if !matches!(
        automated_access.as_str(),
        "permitted" | "silent" | "prohibited" | "unknown"
    ) {
        return Err(format!(
            "terms_access_value ({file_label}): invalid automated_access `{automated_access}`"
        ));
    }
    let licence_class = req_str(&doc.root, "licence_class", file_label)?.to_owned();
    if !matches!(licence_class.as_str(), "L0" | "L1" | "L2" | "L3" | "L4") {
        return Err(format!(
            "terms_licence_class ({file_label}): invalid licence_class `{licence_class}`"
        ));
    }
    let requires_key = doc
        .root
        .get("requires_key")
        .and_then(toml_lite::Value::as_bool)
        .unwrap_or(false);
    let is_ebb = doc
        .root
        .get("is_ebb")
        .and_then(toml_lite::Value::as_bool)
        .unwrap_or(false);
    let fixture = doc
        .root
        .get("fixture")
        .and_then(toml_lite::Value::as_bool)
        .unwrap_or(false);

    Ok(TermsReading {
        host,
        terms_file_sha256,
        reader_role,
        read_at,
        read_at_epoch,
        terms_url,
        terms_sha256,
        robots_sha256,
        client_string,
        robots_disallow,
        automated_access,
        licence_class,
        requires_key,
        is_ebb,
        fixture,
    })
}

/// Checks robots.txt disallow rules (supports prefix rules and `*` wildcard globs like `/*archive/`).
pub(crate) fn path_is_disallowed_by_robots(path: &str, disallow_rules: &[String]) -> bool {
    for rule in disallow_rules {
        if rule.is_empty() {
            continue;
        }
        if rule == "/" {
            return true;
        }
        if rule.contains('*') {
            if wildcard_prefix_match(rule, path) {
                return true;
            }
        } else if path.starts_with(rule) {
            return true;
        }
    }
    false
}

fn wildcard_prefix_match(pattern: &str, text: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    let mut idx = 0usize;
    for (pi, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        if pi == 0 {
            if !text.starts_with(part) {
                return false;
            }
            idx = part.len();
        } else {
            let Some(found) = text[idx..].find(part) else {
                return false;
            };
            idx += found + part.len();
        }
    }
    true
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RefusalDecision {
    pub(crate) code: Option<u16>,
    pub(crate) outcome: String,
    pub(crate) detail: String,
}

/// Evaluates terms, licence class, EBB, key requirement, and robots disallow before any request.
pub(crate) fn check_terms_and_robots(
    terms: Option<&TermsReading>,
    url: &ParsedUrl,
    client_ua: &str,
    now_epoch: i64,
) -> Result<(), RefusalDecision> {
    if is_ebb_host(&url.host) {
        return Err(RefusalDecision {
            code: Some(REFUSAL_TERMS_UNRESOLVED),
            outcome: "refused{340 TermsUnresolved}".to_owned(),
            detail: format!("EBB host `{}` forbidden under OPEN-EBB-HARVEST default", url.host),
        });
    }
    if is_keyed_url(url) {
        return Err(RefusalDecision {
            code: Some(REFUSAL_ACCESS_CONTROL),
            outcome: "refused{342 AccessControlPresent}".to_owned(),
            detail: format!("keyed endpoint on `{}` forbidden under OPEN-DATA-KEY default", url.host),
        });
    }

    let Some(t) = terms else {
        return Err(RefusalDecision {
            code: Some(REFUSAL_TERMS_UNRESOLVED),
            outcome: "refused{340 TermsUnresolved}".to_owned(),
            detail: format!("missing manual terms reading for host `{}`", url.host),
        });
    };

    if t.is_ebb {
        return Err(RefusalDecision {
            code: Some(REFUSAL_TERMS_UNRESOLVED),
            outcome: "refused{340 TermsUnresolved}".to_owned(),
            detail: format!("host `{}` marked as EBB; forbidden under OPEN-EBB-HARVEST default", t.host),
        });
    }
    if t.requires_key {
        return Err(RefusalDecision {
            code: Some(REFUSAL_ACCESS_CONTROL),
            outcome: "refused{342 AccessControlPresent}".to_owned(),
            detail: format!("host `{}` requires API key; refused under OPEN-DATA-KEY default", t.host),
        });
    }
    if t.licence_class == "L4" {
        return Err(RefusalDecision {
            code: Some(REFUSAL_RESTRICTED_CLASS),
            outcome: "refused{343 RestrictedClass}".to_owned(),
            detail: format!("host `{}` is licence class L4", t.host),
        });
    }
    if matches!(t.automated_access.as_str(), "unknown" | "prohibited") {
        return Err(RefusalDecision {
            code: Some(REFUSAL_TERMS_UNRESOLVED),
            outcome: "refused{340 TermsUnresolved}".to_owned(),
            detail: format!(
                "host `{}` automated_access is `{}`",
                t.host, t.automated_access
            ),
        });
    }
    if !is_valid_sha256_digest(&t.terms_sha256) || !is_valid_sha256_digest(&t.robots_sha256) {
        return Err(RefusalDecision {
            code: Some(REFUSAL_TERMS_UNRESOLVED),
            outcome: "refused{340 TermsUnresolved}".to_owned(),
            detail: format!(
                "host `{}` terms_sha256 or robots_sha256 is missing or unverified",
                t.host
            ),
        });
    }
    if t.client_string != client_ua {
        return Err(RefusalDecision {
            code: Some(REFUSAL_TERMS_UNRESOLVED),
            outcome: "refused{340 TermsUnresolved}".to_owned(),
            detail: format!(
                "host `{}` terms reading client_string does not match pinned user_agent",
                t.host
            ),
        });
    }
    let age_secs = now_epoch - t.read_at_epoch;
    if !(0..=TERMS_MAX_AGE_SECS).contains(&age_secs) {
        return Err(RefusalDecision {
            code: Some(REFUSAL_TERMS_UNRESOLVED),
            outcome: "refused{340 TermsUnresolved}".to_owned(),
            detail: format!(
                "host `{}` terms reading at `{}` is expired or future (age_secs={age_secs}, max={TERMS_MAX_AGE_SECS})",
                t.host, t.read_at
            ),
        });
    }
    if path_is_disallowed_by_robots(&url.path, &t.robots_disallow) {
        return Err(RefusalDecision {
            code: Some(REFUSAL_ROBOTS_DISALLOWED),
            outcome: "refused{341 RobotsDisallowed}".to_owned(),
            detail: format!("path `{}` is disallowed by robots.txt for `{}`", url.path, t.host),
        });
    }
    Ok(())
}

// ============================================================================
// Deterministic Backoff (BD-232 / §47.4)
// ============================================================================

/// Computes deterministic jittered wait seconds on HTTP 429/503 or transport failure:
/// `w_k = min(W_max, W_0 * 2^k) * u`, `u ~ U(0.5, 1.5)` derived deterministically from
/// `(jitter_seed, seq)`, honoring `Retry-After` when present; at `k >= 6` consecutive failures,
/// pauses 24 h (86,400 s).
pub(crate) fn compute_backoff_secs(
    w0_secs: u64,
    wmax_secs: u64,
    consecutive_failures: u32,
    retry_after_secs: Option<u64>,
    jitter_seed: u64,
    seq: u64,
) -> u64 {
    if consecutive_failures >= MAX_CONSECUTIVE_FAILURES {
        return PAUSE_AFTER_SIX_FAILURES_SECS.max(retry_after_secs.unwrap_or(0));
    }
    let exp = consecutive_failures.min(20);
    let factor = 1u64.checked_shl(exp).unwrap_or(u64::MAX);
    let raw = w0_secs.saturating_mul(factor).min(wmax_secs);

    // Deterministic u in [0.5, 1.5) via SHA-256(jitter_seed || seq) scaled to 1_000_000 ppm.
    let mut seed_buf = [0u8; 16];
    seed_buf[..8].copy_from_slice(&jitter_seed.to_be_bytes());
    seed_buf[8..].copy_from_slice(&seq.to_be_bytes());
    let digest = sha256::hash(&seed_buf);
    let sample = u64::from_be_bytes([
        digest[0], digest[1], digest[2], digest[3], digest[4], digest[5], digest[6], digest[7],
    ]);
    // u_millionths in [500_000, 1_500_000)
    let u_millionths = 500_000u64 + (sample % 1_000_000);
    let jittered = ((u128::from(raw) * u128::from(u_millionths) + 500_000) / 1_000_000) as u64;
    let wait = jittered.max(1);
    match retry_after_secs {
        Some(ra) => wait.max(ra),
        None => wait,
    }
}

pub(crate) fn parse_retry_after_header(value: &str) -> Option<u64> {
    let trimmed = value.trim();
    trimmed.parse::<u64>().ok()
}

// ============================================================================
// Append-only Hash-Chained Request Log (`fpline.capturelog/1`)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ClientExecObservation {
    pub(crate) bin: String,
    pub(crate) bin_digest: String,
    pub(crate) argv: Vec<String>,
    pub(crate) exit: Option<i32>,
    pub(crate) signal: Option<i32>,
    pub(crate) elapsed_ms: u64,
}

impl ClientExecObservation {
    fn to_canonical_json(&self) -> String {
        format!(
            "{{\"bin\":{},\"bin_digest\":{},\"argv\":{},\"exit\":{},\"signal\":{},\"elapsed_ms\":{}}}",
            json_lite::escape_str(&self.bin),
            json_lite::escape_str(&self.bin_digest),
            json_lite::str_array(&self.argv),
            opt_i32_json(self.exit),
            opt_i32_json(self.signal),
            self.elapsed_ms,
        )
    }

    fn from_json(val: &json_lite::Json) -> Result<Option<Self>, String> {
        if matches!(val, json_lite::Json::Null) {
            return Ok(None);
        }
        let obj = val
            .as_object()
            .ok_or_else(|| "`client_exec` must be null or JSON object".to_owned())?;
        let get_str = |k: &str| -> Result<String, String> {
            obj.get(k)
                .and_then(json_lite::Json::as_str)
                .map(str::to_owned)
                .ok_or_else(|| format!("missing string `client_exec.{k}`"))
        };
        let argv_arr = obj
            .get("argv")
            .and_then(json_lite::Json::as_array)
            .ok_or_else(|| "missing array `client_exec.argv`".to_owned())?;
        let mut argv = Vec::with_capacity(argv_arr.len());
        for item in argv_arr {
            let s = item
                .as_str()
                .ok_or_else(|| "`client_exec.argv` must contain strings".to_owned())?;
            argv.push(s.to_owned());
        }
        let get_opt_i32 = |k: &str| -> Result<Option<i32>, String> {
            match obj.get(k) {
                Some(json_lite::Json::Null) => Ok(None),
                Some(json_lite::Json::Number(n)) => n.parse::<i32>()
                    .map(Some).map_err(|_| format!("out-of-range client_exec.{k}")),
                _ => Err(format!("missing or invalid nullable integer client_exec.{k}")),
            }
        };
        let elapsed_ms = obj
            .get("elapsed_ms")
            .and_then(json_lite::Json::as_i64)
            .and_then(|n| u64::try_from(n).ok())
            .ok_or_else(|| "missing u64 `client_exec.elapsed_ms`".to_owned())?;
        Ok(Some(Self {
            bin: get_str("bin")?,
            bin_digest: get_str("bin_digest")?,
            argv,
            exit: get_opt_i32("exit")?,
            signal: get_opt_i32("signal")?,
            elapsed_ms,
        }))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CaptureLogEntry {
    pub(crate) event: String,
    pub(crate) seq: u64,
    pub(crate) prev: Option<String>,
    pub(crate) feed: String,
    pub(crate) host: String,
    pub(crate) request_id: String,
    pub(crate) manifest_sha256: String,
    pub(crate) terms_sha256: Option<String>,
    pub(crate) client_name: String,
    pub(crate) client_path: String,
    pub(crate) client_version: String,
    pub(crate) client_executable_sha256: String,
    pub(crate) client_executable_blake3: String,
    pub(crate) client_profile_id: String,
    pub(crate) client_profile_sha256: String,
    pub(crate) client_user_agent: String,
    pub(crate) client_exec: Option<ClientExecObservation>,
    pub(crate) method: String,
    pub(crate) url: String,
    pub(crate) started_at: String,
    pub(crate) ended_at: String,
    pub(crate) status: Option<u16>,
    pub(crate) location: Option<String>,
    pub(crate) etag: Option<String>,
    pub(crate) last_modified: Option<String>,
    pub(crate) content_type: Option<String>,
    pub(crate) content_length: Option<u64>,
    pub(crate) retry_after: Option<String>,
    pub(crate) bytes: Option<u64>,
    pub(crate) sha256: Option<String>,
    pub(crate) outcome: String,
    pub(crate) refusal_code: Option<u16>,
    pub(crate) budget_before: u32,
    pub(crate) budget_after: u32,
    pub(crate) cooldown_until: Option<String>,
    pub(crate) retry_after_until: Option<String>,
    pub(crate) consecutive_failures: u32,
    pub(crate) jitter_seed: u64,
    pub(crate) slot: Option<String>,
    pub(crate) last_object_sha256: Option<String>,
}

impl CaptureLogEntry {
    pub(crate) fn to_canonical_json_line(&self) -> String {
        let client_json = format!(
            "{{\"name\":{},\"path\":{},\"version\":{},\"executable_sha256\":{},\"executable_blake3\":{},\"profile_id\":{},\"profile_sha256\":{},\"user_agent\":{}}}",
            json_lite::escape_str(&self.client_name),
            json_lite::escape_str(&self.client_path),
            json_lite::escape_str(&self.client_version),
            json_lite::escape_str(&self.client_executable_sha256),
            json_lite::escape_str(&self.client_executable_blake3),
            json_lite::escape_str(&self.client_profile_id),
            json_lite::escape_str(&self.client_profile_sha256),
            json_lite::escape_str(&self.client_user_agent),
        );
        let client_exec_json = self
            .client_exec
            .as_ref()
            .map_or_else(|| "null".to_owned(), ClientExecObservation::to_canonical_json);
        format!(
            "{{\"schema\":{},\"event\":{},\"seq\":{},\"prev\":{},\"feed\":{},\"host\":{},\"request_id\":{},\"manifest_sha256\":{},\"terms_sha256\":{},\"client\":{},\"client_exec\":{},\"method\":{},\"url\":{},\"started_at\":{},\"ended_at\":{},\"status\":{},\"location\":{},\"etag\":{},\"last_modified\":{},\"content_type\":{},\"content_length\":{},\"retry_after\":{},\"bytes\":{},\"sha256\":{},\"outcome\":{},\"refusal_code\":{},\"budget_before\":{},\"budget_after\":{},\"cooldown_until\":{},\"retry_after_until\":{},\"consecutive_failures\":{},\"jitter_seed\":{},\"slot\":{},\"last_object_sha256\":{}}}",
            json_lite::escape_str(CAPTURELOG_SCHEMA),
            json_lite::escape_str(&self.event),
            self.seq,
            json_lite::opt_str(self.prev.as_deref()),
            json_lite::escape_str(&self.feed),
            json_lite::escape_str(&self.host),
            json_lite::escape_str(&self.request_id),
            json_lite::escape_str(&self.manifest_sha256),
            json_lite::opt_str(self.terms_sha256.as_deref()),
            client_json,
            client_exec_json,
            json_lite::escape_str(&self.method),
            json_lite::escape_str(&self.url),
            json_lite::escape_str(&self.started_at),
            json_lite::escape_str(&self.ended_at),
            json_lite::opt_u16(self.status),
            json_lite::opt_str(self.location.as_deref()),
            json_lite::opt_str(self.etag.as_deref()),
            json_lite::opt_str(self.last_modified.as_deref()),
            json_lite::opt_str(self.content_type.as_deref()),
            json_lite::opt_u64(self.content_length),
            json_lite::opt_str(self.retry_after.as_deref()),
            json_lite::opt_u64(self.bytes),
            json_lite::opt_str(self.sha256.as_deref()),
            json_lite::escape_str(&self.outcome),
            json_lite::opt_u16(self.refusal_code),
            self.budget_before,
            self.budget_after,
            json_lite::opt_str(self.cooldown_until.as_deref()),
            json_lite::opt_str(self.retry_after_until.as_deref()),
            self.consecutive_failures,
            json_lite::escape_str(&self.jitter_seed.to_string()),
            json_lite::opt_str(self.slot.as_deref()),
            json_lite::opt_str(self.last_object_sha256.as_deref()),
        )
    }

    fn from_json_line(line: &str) -> Result<Self, String> {
        let parsed = json_lite::parse(line)?;
        let obj = parsed
            .as_object()
            .ok_or_else(|| "capturelog line must be JSON object".to_owned())?;
        let schema = obj
            .get("schema")
            .and_then(json_lite::Json::as_str)
            .ok_or_else(|| "missing `schema`".to_owned())?;
        if schema != CAPTURELOG_SCHEMA {
            return Err(format!("unexpected capturelog schema `{schema}`"));
        }
        let get_str = |k: &str| -> Result<String, String> {
            obj.get(k)
                .and_then(json_lite::Json::as_str)
                .map(str::to_owned)
                .ok_or_else(|| format!("missing string `{k}`"))
        };
        let get_opt_str = |k: &str| -> Result<Option<String>, String> {
            match obj.get(k) {
                Some(json_lite::Json::Null) => Ok(None),
                Some(json_lite::Json::Str(s)) => Ok(Some(s.clone())),
                _ => Err(format!("missing or invalid nullable string `{k}`")),
            }
        };
        let get_u64 = |k: &str| -> Result<u64, String> {
            obj.get(k)
                .and_then(json_lite::Json::as_i64)
                .and_then(|n| u64::try_from(n).ok())
                .ok_or_else(|| format!("missing u64 `{k}`"))
        };
        let get_u32 = |k: &str| -> Result<u32, String> {
            u32::try_from(get_u64(k)?).map_err(|_| format!("out-of-range u32 `{k}`"))
        };
        let get_opt_u64 = |k: &str| -> Result<Option<u64>, String> {
            match obj.get(k) {
                Some(json_lite::Json::Null) => Ok(None),
                Some(json_lite::Json::Number(n)) => n.parse::<u64>()
                    .map(Some)
                    .map_err(|_| format!("invalid nullable u64 `{k}`")),
                _ => Err(format!("missing or invalid nullable u64 `{k}`")),
            }
        };
        let get_opt_u16 = |k: &str| -> Result<Option<u16>, String> {
            get_opt_u64(k)?
                .map(|n| u16::try_from(n).map_err(|_| format!("out-of-range nullable u16 `{k}`")))
                .transpose()
        };
        let client_obj = obj
            .get("client")
            .and_then(json_lite::Json::as_object)
            .ok_or_else(|| "missing `client` object".to_owned())?;
        let get_cstr = |k: &str| -> Result<String, String> {
            client_obj
                .get(k)
                .and_then(json_lite::Json::as_str)
                .map(str::to_owned)
                .ok_or_else(|| format!("missing `client.{k}`"))
        };
        let client_exec = match obj.get("client_exec") {
            Some(v) => ClientExecObservation::from_json(v)?,
            None => None,
        };
        let jitter_seed_str = get_str("jitter_seed")?;
        let jitter_seed = jitter_seed_str
            .parse::<u64>()
            .map_err(|_| format!("invalid jitter_seed `{jitter_seed_str}`"))?;

        Ok(Self {
            event: get_str("event")?,
            seq: get_u64("seq")?,
            prev: get_opt_str("prev")?,
            feed: get_str("feed")?,
            host: get_str("host")?,
            request_id: get_str("request_id")?,
            manifest_sha256: get_str("manifest_sha256")?,
            terms_sha256: get_opt_str("terms_sha256")?,
            client_name: get_cstr("name")?,
            client_path: get_cstr("path")?,
            client_version: get_cstr("version")?,
            client_executable_sha256: get_cstr("executable_sha256")?,
            client_executable_blake3: get_cstr("executable_blake3")?,
            client_profile_id: get_cstr("profile_id")?,
            client_profile_sha256: get_cstr("profile_sha256")?,
            client_user_agent: get_cstr("user_agent")?,
            client_exec,
            method: get_str("method")?,
            url: get_str("url")?,
            started_at: get_str("started_at")?,
            ended_at: get_str("ended_at")?,
            status: get_opt_u16("status")?,
            location: get_opt_str("location")?,
            etag: get_opt_str("etag")?,
            last_modified: get_opt_str("last_modified")?,
            content_type: get_opt_str("content_type")?,
            content_length: get_opt_u64("content_length")?,
            retry_after: get_opt_str("retry_after")?,
            bytes: get_opt_u64("bytes")?,
            sha256: get_opt_str("sha256")?,
            outcome: get_str("outcome")?,
            refusal_code: get_opt_u16("refusal_code")?,
            budget_before: get_u32("budget_before")?,
            budget_after: get_u32("budget_after")?,
            cooldown_until: get_opt_str("cooldown_until")?,
            retry_after_until: get_opt_str("retry_after_until")?,
            consecutive_failures: get_u32("consecutive_failures")?,
            jitter_seed,
            slot: get_opt_str("slot")?,
            last_object_sha256: get_opt_str("last_object_sha256")?,
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct FeedState {
    pub(crate) next_seq: u64,
    pub(crate) last_line_sha256: Option<String>,
    pub(crate) fenced: bool,
    pub(crate) drain_pending: bool,
    pub(crate) last_etag: Option<String>,
    pub(crate) last_modified: Option<String>,
    pub(crate) last_object_sha256: Option<String>,
    pub(crate) last_slot: Option<String>,
    pub(crate) cooldown_until: Option<String>,
    pub(crate) retry_after_until: Option<String>,
    pub(crate) consecutive_failures: u32,
    pub(crate) last_budget_after: Option<(i64, u32)>,
}

fn feed_dir(capture_dir: &Path, feed_id: &str) -> Result<PathBuf, String> {
    if !is_safe_identifier(feed_id) {
        return Err(format!("unsafe feed id `{feed_id}`"));
    }
    Ok(capture_dir.join(feed_id))
}

fn feed_log_path(capture_dir: &Path, feed_id: &str) -> Result<PathBuf, String> {
    Ok(feed_dir(capture_dir, feed_id)?.join("requests.ndjson"))
}

fn feed_objects_dir(capture_dir: &Path, feed_id: &str) -> Result<PathBuf, String> {
    Ok(feed_dir(capture_dir, feed_id)?.join("objects"))
}

fn feed_fence_marker_path(capture_dir: &Path, feed_id: &str) -> Result<PathBuf, String> {
    Ok(feed_dir(capture_dir, feed_id)?.join("FENCE"))
}

/// Reads and verifies the entire hash chain of `capture/<feed>/requests.ndjson`.
/// Returns `(entries, last_line_sha256)`. Fails with the exact `seq` on any 1-byte tamper.
pub(crate) fn read_and_verify_chain(
    log_path: &Path,
) -> Result<(Vec<CaptureLogEntry>, Option<String>), String> {
    if !log_path.exists() {
        return Ok((Vec::new(), None));
    }
    let raw = fs::read_to_string(log_path)
        .map_err(|e| format!("capturelog_read ({}): {e}", log_path.display()))?;
    if !raw.is_empty() && !raw.ends_with('\n') {
        return Err("capturelog_corrupt: incomplete final record (missing newline)".to_owned());
    }
    let mut entries = Vec::new();
    let mut expected_prev: Option<String> = None;

    for (idx, line) in raw.lines().enumerate() {
        let expected_seq = idx as u64;
        let entry = CaptureLogEntry::from_json_line(line)
            .map_err(|e| format!("capturelog_corrupt at seq {expected_seq}: {e}"))?;
        if entry.seq != expected_seq {
            return Err(format!(
                "capturelog_seq_mismatch at seq {expected_seq}: found seq {}",
                entry.seq
            ));
        }
        if entry.prev != expected_prev {
            return Err(format!(
                "capturelog_chain_broken at seq {expected_seq}: expected prev `{expected_prev:?}`, found `{:?}`",
                entry.prev
            ));
        }
        expected_prev = Some(sha256::prefixed_digest(line.as_bytes()));
        entries.push(entry);
    }

    Ok((entries, expected_prev))
}

/// Appends one canonical line to `requests.ndjson` using `O_APPEND` + `fsync` (`sync_all`).
/// Never modifies any earlier byte.
fn append_log_entry(log_path: &Path, entry: &CaptureLogEntry) -> Result<String, String> {
    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create capture dir {}: {e}", parent.display()))?;
    }
    let line = entry.to_canonical_json_line();
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
        .map_err(|e| format!("cannot open {} O_APPEND: {e}", log_path.display()))?;
    file.write_all(line.as_bytes())
        .and_then(|()| file.write_all(b"\n"))
        .and_then(|()| file.sync_all())
        .map_err(|e| format!("failed append+fsync on {}: {e}", log_path.display()))?;
    Ok(sha256::prefixed_digest(line.as_bytes()))
}

/// Stores raw response bytes immutably at `capture/<feed>/objects/<sha256_hex>`.
/// Content-addressed: never rewrites an existing object; verifies existing bytes match hash.
fn store_immutable_object(
    capture_dir: &Path,
    feed_id: &str,
    body: &[u8],
) -> Result<(String, PathBuf), String> {
    let hex = sha256::hex_digest(body);
    let prefixed = format!("sha256:{hex}");
    let obj_dir = feed_objects_dir(capture_dir, feed_id)?;
    fs::create_dir_all(&obj_dir)
        .map_err(|e| format!("cannot create objects dir {}: {e}", obj_dir.display()))?;
    let obj_path = obj_dir.join(&hex);
    if obj_path.exists() {
        let existing = fs::read(&obj_path)
            .map_err(|e| format!("cannot read existing object {}: {e}", obj_path.display()))?;
        let existing_hex = sha256::hex_digest(&existing);
        if existing_hex != hex {
            return Err(format!(
                "capture_object_corruption: existing object {} hashed to {existing_hex}",
                obj_path.display()
            ));
        }
        return Ok((prefixed, obj_path));
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&obj_path)
        .map_err(|e| format!("cannot create object {}: {e}", obj_path.display()))?;
    file.write_all(body)
        .and_then(|()| file.sync_all())
        .map_err(|e| format!("failed write+fsync object {}: {e}", obj_path.display()))?;
    Ok((prefixed, obj_path))
}

fn derive_feed_state(entries: &[CaptureLogEntry], last_hash: Option<String>) -> FeedState {
    let mut st = FeedState {
        next_seq: entries.len() as u64,
        last_line_sha256: last_hash,
        ..FeedState::default()
    };

    for e in entries {
        match e.event.as_str() {
            "fence_requested" => {
                st.drain_pending = true;
            }
            "fenced" => {
                st.fenced = true;
                st.drain_pending = false;
            }
            "cursor" => {
                if let Some(slot) = &e.slot {
                    st.last_slot = Some(slot.clone());
                }
                if let Some(obj) = &e.last_object_sha256 {
                    st.last_object_sha256 = Some(obj.clone());
                }
                st.cooldown_until = e.cooldown_until.clone();
                st.retry_after_until = e.retry_after_until.clone();
                st.consecutive_failures = e.consecutive_failures;
                if let Ok(ts) = parse_rfc3339_utc_secs(&e.ended_at) {
                    st.last_budget_after = Some((ts, e.budget_after));
                }
            }
            _ => {
                // Post-fence refusals are audit records, not a new owner cursor.
                if st.fenced { continue; }
                if (e.event == "request" || e.outcome == "gap{missed_slot}")
                    && let Some(slot) = &e.slot
                {
                    st.last_slot = Some(slot.clone());
                }
                if e.outcome == "captured" {
                    if let Some(etag) = &e.etag {
                        st.last_etag = Some(etag.clone());
                    }
                    if let Some(lm) = &e.last_modified {
                        st.last_modified = Some(lm.clone());
                    }
                    if let Some(h) = &e.sha256 {
                        st.last_object_sha256 = Some(h.clone());
                    }
                    if let Some(slot) = &e.slot {
                        st.last_slot = Some(slot.clone());
                    }
                    st.consecutive_failures = 0;
                    st.cooldown_until = None;
                    st.retry_after_until = None;
                } else if e.outcome == "not_modified" {
                    if let Some(etag) = &e.etag {
                        st.last_etag = Some(etag.clone());
                    }
                    if let Some(lm) = &e.last_modified {
                        st.last_modified = Some(lm.clone());
                    }
                    st.consecutive_failures = 0;
                    st.cooldown_until = None;
                    st.retry_after_until = None;
                } else {
                    st.consecutive_failures = e.consecutive_failures;
                    st.cooldown_until = e.cooldown_until.clone();
                    st.retry_after_until = e.retry_after_until.clone();
                }
                if let Ok(ts) = parse_rfc3339_utc_secs(&e.ended_at) {
                    st.last_budget_after = Some((ts, e.budget_after));
                }
            }
        }
    }
    st
}

fn same_frozen_state(a: &CaptureLogEntry, b: &CaptureLogEntry) -> bool {
    a.slot == b.slot
        && a.last_object_sha256 == b.last_object_sha256
        && a.budget_after == b.budget_after
        && a.cooldown_until == b.cooldown_until
        && a.retry_after_until == b.retry_after_until
        && a.consecutive_failures == b.consecutive_failures
}

/// A hash chain establishes byte continuity, not receipt semantics. Bind every
/// receipt to its feed/client and replay the fence protocol before trusting it.
fn validate_capture_receipts(
    entries: &[CaptureLogEntry],
    feed_id: &str,
    manifest: Option<&CaptureManifest>,
    check_handoff: bool,
) -> Result<(bool, Option<CaptureLogEntry>), String> {
    #[derive(Clone, Copy)]
    enum Phase { Active, Draining(i64), Frozen(usize), Fenced(usize) }

    let feed = manifest.map(|m| m.feeds.get(feed_id)
        .ok_or_else(|| format!("capture_unknown_feed: `{feed_id}` is not in the manifest")))
        .transpose()?;
    let mut phase = Phase::Active;
    let mut last_object = None;

    for (index, e) in entries.iter().enumerate() {
        let invalid = |reason: &str| format!("capture_receipt_invalid at seq {}: {reason}", e.seq);
        let method_ok = match feed {
            Some(f) => e.method == f.method(),
            None => e.method == "GET" || e.method == "POST",
        };
        if e.feed != feed_id || !method_ok
            || e.request_id != format!("req-{feed_id}-{:06}", e.seq)
        {
            return Err(invalid("feed, method or request identity mismatch"));
        }
        for digest in [&e.manifest_sha256, &e.client_executable_sha256, &e.client_profile_sha256]
            .into_iter().chain(e.terms_sha256.iter()).chain(e.sha256.iter())
            .chain(e.last_object_sha256.iter())
        {
            if !is_valid_sha256_digest(digest) {
                return Err(invalid("malformed SHA-256 identity"));
            }
        }
        if !is_valid_blake3_digest(&e.client_executable_blake3) {
            return Err(invalid("malformed client BLAKE3 identity"));
        }
        let started = parse_rfc3339_utc_secs(&e.started_at).map_err(|_| invalid("invalid started_at"))?;
        let ended = parse_rfc3339_utc_secs(&e.ended_at).map_err(|_| invalid("invalid ended_at"))?;
        if ended < started { return Err(invalid("ended_at precedes started_at")); }
        for deadline in e.cooldown_until.iter().chain(e.retry_after_until.iter()).chain(e.slot.iter()) {
            parse_rfc3339_utc_secs(deadline).map_err(|_| invalid("invalid cursor timestamp"))?;
        }
        let spent = e.budget_before.checked_sub(e.budget_after)
            .ok_or_else(|| invalid("request increases its budget"))?;
        if spent > 1 || (spent == 1 && e.event != "request") {
            return Err(invalid("invalid request budget charge"));
        }
        let has_response = e.status.is_some() || e.bytes.is_some() || e.sha256.is_some()
            || e.location.is_some() || e.etag.is_some() || e.last_modified.is_some()
            || e.content_type.is_some() || e.content_length.is_some() || e.retry_after.is_some()
            || e.client_exec.is_some();
        if spent == 0 && has_response {
            return Err(invalid("uncharged event contains an HTTP response"));
        }
        if let Some(m) = manifest {
            let f = feed.expect("feed resolved with manifest");
            if e.manifest_sha256 != m.manifest_sha256 {
                return Err(invalid("receipt manifest digest mismatch"));
            }
            if e.client_executable_sha256 != m.client.executable_sha256
                || e.client_executable_blake3 != m.client.executable_blake3
            {
                return Err(format!("handoff_client_pin_mismatch at seq {}", e.seq));
            }
            if e.client_name != m.client.name || e.client_path != m.client.canonical_path
                || e.client_profile_id != m.client.profile_id
                || e.client_profile_sha256 != m.client.profile_sha256
                || e.client_user_agent != m.client.user_agent
                || !version_matches(&e.client_version, &m.client.expected_version)
            {
                return Err(format!("handoff_client_profile_drift at seq {}", e.seq));
            }
            if spent == 1 {
                validate_observed_curl_exec(e, &m.client, f.post_body.as_deref())?;
            }
            // The one hop a feed may follow is admitted only right after the 3xx that named it, in the same poll.
            let follows_hop = e.event == "request" && index > 0
                && f.redirect_hop.as_deref().is_some_and(|base| is_allowed_redirect_hop(base, &e.url))
                && {
                    let p = &entries[index - 1];
                    p.event == "request" && p.outcome == OUTCOME_REDIRECT_HOP && p.url == f.url
                        && p.location.as_deref() == Some(e.url.as_str()) && p.started_at == e.started_at
                };
            // Pre-dispatch refusals may record the off-list target they rejected.
            if (spent == 1 || e.event != "request") && (e.host != f.host || (e.url != f.url && !follows_hop)) {
                return Err(invalid("receipt endpoint differs from allow-listed feed"));
            }
            if e.outcome == OUTCOME_REDIRECT_HOP
                && !(spent == 1 && e.url == f.url
                    && e.status.is_some_and(|s| matches!(s, 301 | 302 | 303 | 307 | 308))
                    && f.redirect_hop.as_deref().zip(e.location.as_deref())
                        .is_some_and(|(base, location)| is_allowed_redirect_hop(base, location)))
            {
                return Err(invalid("redirect hop receipt lacks the feed's allowed 3xx"));
            }
            let hb = m.host_budgets.get(&f.host).ok_or_else(|| invalid("missing host budget"))?;
            if e.budget_before > hb.window_cap || e.budget_after > hb.window_cap {
                return Err(invalid("receipt exceeds the declared host budget"));
            }
            if e.outcome == "captured"
                && (e.bytes.is_some_and(|n| n > m.client.max_bytes)
                    || f.expected_bytes.is_some_and(|n| Some(n) != e.bytes))
            {
                return Err(invalid("captured length differs from the pinned transfer profile"));
            }
        }
        if spent == 1 {
            let url = parse_url(&e.url).map_err(|_| invalid("invalid dispatched URL"))?;
            if url.host != e.host || e.terms_sha256.is_none() || e.bytes.is_none() {
                return Err(invalid("dispatched request lacks matching host, terms or byte count"));
            }
        }
        if e.outcome == "captured" {
            if spent != 1 || e.status != Some(200) || e.sha256.is_none()
                || e.sha256 != e.last_object_sha256 || e.refusal_code.is_some()
                || e.content_length.is_some_and(|len| Some(len) != e.bytes)
            {
                return Err(invalid("captured outcome lacks a complete HTTP 200 receipt"));
            }
        } else {
            if e.sha256.is_some() || e.last_object_sha256 != last_object {
                return Err(invalid("non-capture changes the captured object identity"));
            }
            if e.outcome == "not_modified"
                && (spent != 1 || e.status != Some(304) || e.bytes != Some(0) || e.refusal_code.is_some())
            {
                return Err(invalid("not_modified outcome lacks an HTTP 304 receipt"));
            }
        }

        match e.event.as_str() {
            "request" => {
                if spent == 0 && !(e.outcome.starts_with("refused{") || e.outcome.starts_with("skipped{")) {
                    return Err(invalid("undispatched request is neither refused nor skipped"));
                }
                match phase {
                    Phase::Active if e.outcome == "refused{fenced}" => return Err(invalid("fenced refusal precedes the fence")),
                    Phase::Draining(fence_time) if spent != 1 || started > fence_time => return Err(invalid("new request admitted after drain started")),
                    Phase::Frozen(_) => return Err(invalid("request interrupts cursor/fence adjacency")),
                    Phase::Fenced(cursor_index) => {
                        let cursor = &entries[cursor_index];
                        if spent != 0 || e.outcome != "refused{fenced}"
                            || e.cooldown_until != cursor.cooldown_until
                            || e.retry_after_until != cursor.retry_after_until
                            || e.consecutive_failures != cursor.consecutive_failures
                        {
                            return Err(invalid("activity changes the frozen feed"));
                        }
                    }
                    _ => {}
                }
                if e.outcome == "captured" { last_object = e.sha256.clone(); }
            }
            "gap" => match phase {
                Phase::Active if e.outcome == "gap{missed_slot}" => {}
                Phase::Draining(_) if e.outcome == "gap{in_flight_timeout}" => {}
                _ => return Err(invalid("gap is invalid in this capture lifecycle state")),
            },
            "fence_requested" | "cursor" => {
                let prefix = derive_feed_state(&entries[..index], None);
                if e.slot != prefix.last_slot {
                    return Err(invalid("lifecycle receipt slot differs from replayed feed state"));
                }
                if e.retry_after_until != prefix.retry_after_until {
                    return Err(invalid("lifecycle receipt retry deadline differs from replayed feed state"));
                }
                if e.last_object_sha256 != prefix.last_object_sha256
                    || e.cooldown_until != prefix.cooldown_until
                    || e.consecutive_failures != prefix.consecutive_failures
                {
                    return Err(invalid("lifecycle receipt differs from replayed feed state"));
                }
                phase = match (e.event.as_str(), phase) {
                    ("fence_requested", Phase::Active) if e.outcome == "skipped{fence_requested}" => Phase::Draining(started),
                    ("cursor", Phase::Draining(_)) if e.outcome == "skipped{cursor_frozen}" => Phase::Frozen(index),
                    _ => return Err(invalid("invalid fence/cursor transition")),
                };
            }
            "fenced" => match phase {
                Phase::Frozen(cursor_index) if cursor_index + 1 == index
                    && e.outcome == "skipped{fenced}"
                    && same_frozen_state(e, &entries[cursor_index]) => phase = Phase::Fenced(cursor_index),
                _ => return Err(invalid("fenced must immediately follow its matching frozen cursor")),
            },
            _ => return Err(invalid("unknown capture lifecycle event")),
        }
    }

    match phase {
        Phase::Fenced(index) => Ok((true, Some(entries[index].clone()))),
        _ if check_handoff => Err(format!("handoff_not_fenced: feed `{feed_id}` has no completed cursor/fence pair")),
        Phase::Frozen(index) => Ok((false, Some(entries[index].clone()))),
        _ => Ok((false, None)),
    }
}

struct HostAdmission {
    remaining_budget: u32,
    rate_available: bool,
}

/// Replay the window cap and token bucket across every feed on a host. Tokens
/// are integer thousandths; day/week boundaries never replenish burst credit.
fn compute_host_admission_as_of(
    capture_dir: &Path,
    manifest: &CaptureManifest,
    host: &str,
    now_epoch: i64,
    only_up_to_as_of: bool,
) -> Result<HostAdmission, String> {
    let hb = manifest
        .host_budgets
        .get(host)
        .ok_or_else(|| format!("missing host budget for `{host}`"))?;
    let current_bucket = hb.window.bucket(now_epoch);
    let mut spent_by_window = BTreeMap::<i64, u32>::new();
    let mut sent_at = Vec::new();

    for feed in manifest.feeds.values().filter(|f| f.host == host) {
        let log_path = feed_log_path(capture_dir, &feed.id)?;
        let (entries, _) = read_and_verify_chain(&log_path)?;
        validate_capture_receipts(&entries, &feed.id, Some(manifest), false)?;
        for e in entries {
            if e.budget_before > e.budget_after {
                let entry_ts = parse_rfc3339_utc_secs(&e.started_at)?;
                if entry_ts > now_epoch {
                    if only_up_to_as_of { continue; }
                    return Err(format!("capture_clock_regression: `{host}` has a request after the proposed clock"));
                }
                let spent = spent_by_window.entry(hb.window.bucket(entry_ts)).or_default();
                *spent = spent.checked_add(1).ok_or_else(|| "capture_budget_history_overflow".to_owned())?;
                if *spent > hb.window_cap {
                    return Err(format!("capture_budget_history_exceeded: `{host}` exceeded its window cap"));
                }
                sent_at.push(entry_ts);
            }
        }
    }

    sent_at.sort_unstable();
    let capacity = u128::from(hb.burst) * 1_000;
    let mut tokens = capacity;
    let mut last = sent_at.first().copied().unwrap_or(now_epoch);
    for ts in sent_at {
        tokens = (tokens + u128::from(ts.saturating_sub(last) as u64) * u128::from(hb.max_rate_millihz)).min(capacity);
        if tokens < 1_000 {
            return Err(format!("capture_rate_history_exceeded: `{host}` exceeded its declared rate/burst"));
        }
        tokens -= 1_000;
        last = ts;
    }
    tokens = (tokens + u128::from(now_epoch.saturating_sub(last) as u64) * u128::from(hb.max_rate_millihz)).min(capacity);
    Ok(HostAdmission {
        remaining_budget: hb.window_cap - spent_by_window.get(&current_bucket).copied().unwrap_or(0),
        rate_available: tokens >= 1_000,
    })
}

fn compute_host_admission(
    capture_dir: &Path,
    manifest: &CaptureManifest,
    host: &str,
    now_epoch: i64,
) -> Result<HostAdmission, String> {
    compute_host_admission_as_of(capture_dir, manifest, host, now_epoch, false)
}

fn compute_host_remaining_budget_as_of(
    capture_dir: &Path,
    manifest: &CaptureManifest,
    host: &str,
    as_of_epoch: i64,
    only_up_to_as_of: bool,
) -> Result<u32, String> {
    Ok(compute_host_admission_as_of(
        capture_dir, manifest, host, as_of_epoch, only_up_to_as_of,
    )?.remaining_budget)
}

fn compute_host_remaining_budget(
    capture_dir: &Path,
    manifest: &CaptureManifest,
    host: &str,
    now_epoch: i64,
) -> Result<u32, String> {
    Ok(compute_host_admission(capture_dir, manifest, host, now_epoch)?.remaining_budget)
}

// ============================================================================
// External Pinned `curl` Execution (std::process::Command, NO auto-redirects)
// ============================================================================

#[derive(Debug, Clone)]
struct HttpResponse {
    status: u16,
    location: Option<String>,
    etag: Option<String>,
    last_modified: Option<String>,
    content_type: Option<String>,
    content_length: Option<u64>,
    retry_after: Option<String>,
    body: Vec<u8>,
    transport_error: Option<String>,
    exec: ClientExecObservation,
}

fn parse_http_headers(raw_headers: &[u8]) -> (Option<u16>, BTreeMap<String, String>) {
    let text = String::from_utf8_lossy(raw_headers);
    let mut status = None;
    let mut headers = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if let Some(rest) = line.strip_prefix("HTTP/") {
            // Discard proxy/100/103 metadata when the final response starts.
            status = None;
            headers.clear();
            let mut parts = rest.split_whitespace();
            let _ver = parts.next();
            if let Some(code_str) = parts.next()
                && let Ok(code) = code_str.parse::<u16>()
            {
                status = Some(code);
            }
        } else if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
        }
    }
    (status, headers)
}

fn pinned_request_command(
    client: &ClientPin,
    url: &str,
    etag: Option<&str>,
    last_modified: Option<&str>,
    post_body: Option<&str>,
    hdr_path: &Path,
    body_path: &Path,
) -> Result<Command, String> {
    let mut cmd = build_curl_command(&client.canonical_path)?;
    cmd.arg("--silent")
        .arg("--show-error")
        .arg("--no-location")
        .arg("--globoff")
        .arg("--proto")
        .arg(format!("={}", client.allowed_schemes.join(",")))
        .arg("--proxy")
        .arg("")
        .arg("--noproxy")
        .arg("*")
        .arg("--connect-timeout")
        .arg(client.connect_timeout_secs.to_string())
        .arg("--max-time")
        .arg(client.max_time_secs.to_string())
        .arg("--max-filesize")
        .arg(client.max_bytes.to_string())
        .arg("-A")
        .arg(&client.user_agent)
        .arg("-H")
        .arg(format!("Accept-Encoding: {}", client.accept_encoding))
        .arg("-D")
        .arg(hdr_path)
        .arg("-o")
        .arg(body_path);

    if let Some(tag) = etag {
        cmd.arg("-H").arg(format!("If-None-Match: {tag}"));
    }
    if let Some(lm) = last_modified {
        cmd.arg("-H").arg(format!("If-Modified-Since: {lm}"));
    }
    // A pinned POST sends its manifest body verbatim; `--data-binary` makes curl use POST and keeps the bytes.
    if let Some(body) = post_body {
        cmd.arg("-H")
            .arg(format!("Content-Type: {POST_CONTENT_TYPE}"))
            .arg("--data-binary")
            .arg(body);
    }

    cmd.arg("--").arg(url);
    Ok(cmd)
}

fn execute_pinned_curl(
    client: &ClientPin,
    url: &str,
    etag: Option<&str>,
    last_modified: Option<&str>,
    post_body: Option<&str>,
    tmp_dir: &Path,
) -> Result<HttpResponse, String> {
    fs::create_dir_all(tmp_dir)
        .map_err(|e| format!("cannot create curl temp dir {}: {e}", tmp_dir.display()))?;
    let seq = TMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_tag = format!("{}-{seq}", std::process::id());
    let hdr_path = tmp_dir.join(format!("hdr-{tmp_tag}.txt"));
    let body_path = tmp_dir.join(format!("body-{tmp_tag}.bin"));

    let bin_bytes = fs::read(&client.canonical_path).map_err(|e| {
        format!(
            "client_pin_mismatch: cannot read pinned client `{}` at spawn: {e}",
            client.canonical_path
        )
    })?;
    let bin_digest = blake3::prefixed_digest(&bin_bytes);
    if bin_digest != client.executable_blake3 {
        return Err(format!(
            "client_pin_mismatch (executable_blake3): executable blake3 changed before spawn for `{}` (pinned={}, observed={bin_digest})",
            client.canonical_path, client.executable_blake3
        ));
    }

    let mut cmd = pinned_request_command(client, url, etag, last_modified, post_body, &hdr_path, &body_path)?;
    let argv = cmd.get_args().map(|arg| arg.to_string_lossy().into_owned()).collect();
    let t0 = Instant::now();
    let out = cmd
        .output()
        .map_err(|e| format!("failed spawning pinned client `{}`: {e}", client.canonical_path))?;
    let elapsed_ms = u64::try_from(t0.elapsed().as_millis()).unwrap_or(u64::MAX);

    let raw_headers = fs::read(&hdr_path).unwrap_or_default();
    let body = fs::read(&body_path).unwrap_or_default();
    let _ = fs::remove_file(&hdr_path);
    let _ = fs::remove_file(&body_path);

    let (status_opt, hdrs) = parse_http_headers(&raw_headers);
    let exit_opt = out.status.code();
    let signal_opt = exit_signal(&out.status);
    let exit_code = exit_opt.unwrap_or(-1);
    let stderr_msg = String::from_utf8_lossy(&out.stderr).trim().to_owned();

    let transport_error = if !out.status.success() {
        let class = match exit_code {
            18 => "partial_file",
            28 => "timeout",
            _ => "transport",
        };
        Some(format!("{class}:exit={exit_code}:{stderr_msg}"))
    } else {
        None
    };

    let content_length = hdrs
        .get("content-length")
        .and_then(|s| s.parse::<u64>().ok());

    let exec = ClientExecObservation {
        bin: client.name.clone(),
        bin_digest,
        argv,
        exit: exit_opt,
        signal: signal_opt,
        elapsed_ms,
    };

    Ok(HttpResponse {
        status: status_opt.unwrap_or(0),
        location: hdrs.get("location").cloned(),
        etag: hdrs.get("etag").cloned(),
        last_modified: hdrs.get("last-modified").cloned(),
        content_type: hdrs.get("content-type").cloned(),
        content_length,
        retry_after: hdrs.get("retry-after").cloned(),
        body,
        transport_error,
        exec,
    })
}

// ============================================================================
// Core Poll, Fence/Drain/Freeze, and Verification Operations
// ============================================================================

#[derive(Debug, Clone)]
pub(crate) struct PollOptions {
    pub(crate) feed_id: String,
    pub(crate) url_override: Option<String>,
    pub(crate) now_epoch: i64,
    pub(crate) jitter_seed: u64,
    pub(crate) slot_override: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct PollResult {
    pub(crate) entry: CaptureLogEntry,
    pub(crate) request_sent: bool,
}

struct CaptureEntryContext<'a> {
    manifest: &'a CaptureManifest,
    feed_id: &'a str,
    host: &'a str,
    url: &'a str,
    terms_sha256: Option<&'a str>,
    client_version: &'a str,
    now_str: &'a str,
    budget: u32,
    jitter_seed: u64,
}

fn make_base_entry(
    event: &str,
    seq: u64,
    prev: Option<String>,
    context: &CaptureEntryContext<'_>,
) -> CaptureLogEntry {
    let CaptureEntryContext {
        manifest, feed_id, host, url, terms_sha256, client_version, now_str, budget, jitter_seed,
    } = *context;
    CaptureLogEntry {
        event: event.to_owned(),
        seq,
        prev,
        feed: feed_id.to_owned(),
        host: host.to_owned(),
        request_id: format!("req-{feed_id}-{seq:06}"),
        manifest_sha256: manifest.manifest_sha256.clone(),
        terms_sha256: terms_sha256.map(str::to_owned),
        client_name: manifest.client.name.clone(),
        client_path: manifest.client.canonical_path.clone(),
        client_version: client_version.to_owned(),
        client_executable_sha256: manifest.client.executable_sha256.clone(),
        client_executable_blake3: manifest.client.executable_blake3.clone(),
        client_profile_id: manifest.client.profile_id.clone(),
        client_profile_sha256: manifest.client.profile_sha256.clone(),
        client_user_agent: manifest.client.user_agent.clone(),
        client_exec: None,
        method: manifest.feeds.get(feed_id).map_or("GET", FeedSpec::method).to_owned(),
        url: url.to_owned(),
        started_at: now_str.to_owned(),
        ended_at: now_str.to_owned(),
        status: None,
        location: None,
        etag: None,
        last_modified: None,
        content_type: None,
        content_length: None,
        retry_after: None,
        bytes: None,
        sha256: None,
        outcome: String::new(),
        refusal_code: None,
        budget_before: budget,
        budget_after: budget,
        cooldown_until: None,
        retry_after_until: None,
        consecutive_failures: 0,
        jitter_seed,
        slot: None,
        last_object_sha256: None,
    }
}

/// Polls one feed under full BD-232 invariants:
/// 1. Client executable & profile pin verification (refuses WITHOUT mutating cursor/budget on mismatch!)
/// 2. Fence / drain-in-progress check (completes drain & freeze without sending a new request!)
/// 3. Exact allow-list check (rejects off-list URLs and query-string variants!)
/// 4. Manual terms & robots check (340 / 341 / 342 / 343)
/// 5. Cooldown & hard host budget check (345)
/// 6. Pinned external client invocation (no redirects, Accept-Encoding: identity, conditional GET)
/// 7. Response validation (304, 3xx, 401/403, 429/503 backoff, truncated / length mismatch, 200 immutable store)
pub(crate) fn poll_feed(
    manifest: &CaptureManifest,
    terms_dir: &Path,
    capture_dir: &Path,
    opts: &PollOptions,
) -> Result<PollResult, String> {
    // 1. Verify pinned external HTTPS client & invocation profile FIRST!
    // Per Round-6 BDF-034: pin-mismatch, same-version substituted binary, and unbound invocation
    // MUST refuse before invocation AND leave the append-only cursor and budget unchanged.
    let client_version = verify_client_executable(&manifest.client)?;

    let feed = manifest
        .feeds
        .get(&opts.feed_id)
        .ok_or_else(|| format!("refused{{off_allowlist}}: feed `{}` is not on allow-list", opts.feed_id))?;

    let target_url_str = opts.url_override.as_deref().unwrap_or(feed.url.as_str());
    let log_path = feed_log_path(capture_dir, &feed.id)?;
    let (entries, last_hash) = read_and_verify_chain(&log_path)?;
    let state = derive_feed_state(&entries, last_hash);
    let now_str = format_rfc3339_utc_secs(opts.now_epoch);
    let slot = opts.slot_override.clone().unwrap_or_else(|| now_str.clone());
    parse_rfc3339_utc_secs(&slot).map_err(|e| format!("capture_invalid_slot: {e}"))?;
    let admission = compute_host_admission(capture_dir, manifest, &feed.host, opts.now_epoch)?;
    let remaining_budget = admission.remaining_budget;

    // Check external BD-050 FENCE marker file or open drain from prior restart!
    let marker_exists = feed_fence_marker_path(capture_dir, &feed.id)?.exists();
    if state.drain_pending || (marker_exists && !state.fenced) {
        let fenced_entry = complete_fence_drain_and_freeze(
            manifest,
            capture_dir,
            &feed.id,
            opts.now_epoch,
            opts.jitter_seed,
            true,
        )?;
        return Ok(PollResult {
            entry: fenced_entry,
            request_sent: false,
        });
    }

    // Load terms reading if available (for terms_sha256 logging).
    let parsed_target_opt = parse_url(target_url_str).ok();
    let effective_host = parsed_target_opt
        .as_ref()
        .map_or(feed.host.as_str(), |u| u.host.as_str());
    let terms_opt = load_terms_reading(terms_dir, effective_host).ok();
    let terms_sha = terms_opt.as_ref().map(|t| t.terms_file_sha256.clone());

    let entry_context = CaptureEntryContext {
        manifest,
        feed_id: &feed.id,
        host: effective_host,
        url: target_url_str,
        terms_sha256: terms_sha.as_deref(),
        client_version: &client_version,
        now_str: &now_str,
        budget: remaining_budget,
        jitter_seed: opts.jitter_seed,
    };
    let mut entry = make_base_entry("request", state.next_seq, state.last_line_sha256.clone(), &entry_context);
    entry.consecutive_failures = state.consecutive_failures;
    entry.cooldown_until = state.cooldown_until.clone();
    entry.retry_after_until = state.retry_after_until.clone();
    entry.slot = Some(slot);
    entry.last_object_sha256 = state.last_object_sha256.clone();

    // 2. If already fenced -> refuse{fenced} and send nothing!
    if state.fenced {
        entry.outcome = "refused{fenced}".to_owned();
        append_log_entry(&log_path, &entry)?;
        return Ok(PollResult {
            entry,
            request_sent: false,
        });
    }

    // 3. Exact allow-list check (no off-list URL, no extra query string like `?month=`).
    let parsed_url = match parsed_target_opt {
        Some(u) => u,
        None => {
            entry.outcome = "refused{off_allowlist}".to_owned();
            append_log_entry(&log_path, &entry)?;
            return Ok(PollResult {
                entry,
                request_sent: false,
            });
        }
    };

    // Check EBB / keyed even before allow-list so exact refusal codes (340, 342) are recorded.
    if is_ebb_host(&parsed_url.host) {
        entry.outcome = "refused{340 TermsUnresolved}".to_owned();
        entry.refusal_code = Some(REFUSAL_TERMS_UNRESOLVED);
        append_log_entry(&log_path, &entry)?;
        return Ok(PollResult {
            entry,
            request_sent: false,
        });
    }
    if is_keyed_url(&parsed_url) {
        entry.outcome = "refused{342 AccessControlPresent}".to_owned();
        entry.refusal_code = Some(REFUSAL_ACCESS_CONTROL);
        append_log_entry(&log_path, &entry)?;
        return Ok(PollResult {
            entry,
            request_sent: false,
        });
    }

    if target_url_str != feed.url {
        entry.outcome = "refused{off_allowlist}".to_owned();
        append_log_entry(&log_path, &entry)?;
        return Ok(PollResult {
            entry,
            request_sent: false,
        });
    }
    if !manifest
        .client
        .allowed_schemes
        .iter()
        .any(|s| s == &parsed_url.scheme)
        || !manifest
            .client
            .allowed_hosts
            .iter()
            .any(|h| h == &parsed_url.host)
    {
        entry.outcome = "refused{client_profile_drift}".to_owned();
        return Err("client_profile_drift: feed URL scheme or host outside bound client profile".to_owned());
    }

    // 4. Terms & robots check (340 / 341 / 342 / 343).
    if let Err(refusal) = check_terms_and_robots(
        terms_opt.as_ref(),
        &parsed_url,
        &manifest.client.user_agent,
        opts.now_epoch,
    ) {
        entry.outcome = refusal.outcome;
        entry.refusal_code = refusal.code;
        append_log_entry(&log_path, &entry)?;
        return Ok(PollResult {
            entry,
            request_sent: false,
        });
    }

    // 5. Cooldown check.
    if let Some(cd_str) = &state.cooldown_until
        && let Ok(cd_epoch) = parse_rfc3339_utc_secs(cd_str)
        && opts.now_epoch < cd_epoch
    {
        entry.outcome = "skipped{cooldown}".to_owned();
        append_log_entry(&log_path, &entry)?;
        return Ok(PollResult {
            entry,
            request_sent: false,
        });
    }

    // 6. Hard host budget check (345 HostBudgetExceeded).
    if remaining_budget == 0 || !admission.rate_available {
        entry.outcome = "refused{345 HostBudgetExceeded}".to_owned();
        entry.refusal_code = Some(REFUSAL_HOST_BUDGET_EXCEEDED);
        append_log_entry(&log_path, &entry)?;
        return Ok(PollResult {
            entry,
            request_sent: false,
        });
    }

    // 7. Spend 1 budget unit and execute pinned curl!
    entry.budget_after = remaining_budget - 1;
    let hb = manifest
        .host_budgets
        .get(&feed.host)
        .ok_or_else(|| format!("missing host budget for `{}`", feed.host))?;

    // A hop feed's validators belong to its hop target, so only the hop request sends them.
    let conditional = feed.conditional_get && feed.redirect_hop.is_none();
    let send_etag = if conditional { state.last_etag.as_deref() } else { None };
    let send_lm = if conditional { state.last_modified.as_deref() } else { None };
    let tmp_dir = capture_dir.join(".tmp");
    let resp = execute_pinned_curl(
        &manifest.client, target_url_str, send_etag, send_lm, feed.post_body.as_deref(), &tmp_dir,
    )?;
    let ctx = ResponseContext {
        manifest,
        feed,
        hb,
        prior_failures: state.consecutive_failures,
        opts,
        capture_dir,
    };
    let hop_target = classify_response(&ctx, resp, &mut entry, true)?;
    let first_line_sha256 = append_log_entry(&log_path, &entry)?;
    let Some(hop_url) = hop_target else {
        return Ok(PollResult {
            entry,
            request_sent: true,
        });
    };
    follow_redirect_hop(&ctx, terms_opt.as_ref(), &client_version, &state, &entry, first_line_sha256, &hop_url)
}

#[derive(Clone, Copy)]
struct ResponseContext<'a> {
    manifest: &'a CaptureManifest,
    feed: &'a FeedSpec,
    hb: &'a HostBudget,
    prior_failures: u32,
    opts: &'a PollOptions,
    capture_dir: &'a Path,
}

/// Records in `entry` what one response means (BD-232 acceptance 5: a 304, a truncated body and a length
/// mismatch never become `captured`). Returns the redirect target only when `hop_allowed` and the response
/// is a 3xx to the feed's one allowed hop.
fn classify_response(
    ctx: &ResponseContext<'_>,
    resp: HttpResponse,
    entry: &mut CaptureLogEntry,
    hop_allowed: bool,
) -> Result<Option<String>, String> {
    let ResponseContext { manifest, feed, hb, prior_failures, opts, capture_dir } = *ctx;
    entry.client_exec = Some(resp.exec);
    entry.ended_at = format_rfc3339_utc_secs(opts.now_epoch);
    entry.status = if resp.status > 0 {
        Some(resp.status)
    } else {
        None
    };
    entry.location = resp.location.clone();
    entry.etag = resp.etag.clone();
    entry.last_modified = resp.last_modified.clone();
    entry.content_type = resp.content_type.clone();
    entry.content_length = resp.content_length;
    entry.retry_after = resp.retry_after.clone();
    entry.bytes = Some(resp.body.len() as u64);

    if let Some(err_detail) = resp.transport_error {
        if err_detail.starts_with("partial_file:") {
            entry.outcome = "gap{incomplete}".to_owned();
        } else if err_detail.starts_with("timeout:") {
            entry.outcome = "gap{in_flight_timeout}".to_owned();
        } else {
            entry.outcome = "error{transport}".to_owned();
        }
        entry.consecutive_failures = prior_failures.saturating_add(1);
        let wait = compute_backoff_secs(
            hb.backoff_w0_secs,
            hb.backoff_wmax_secs,
            entry.consecutive_failures,
            None,
            opts.jitter_seed,
            entry.seq,
        );
        entry.cooldown_until = Some(format_rfc3339_utc_secs(opts.now_epoch + wait as i64));
        return Ok(None);
    }

    match resp.status {
        304 => {
            entry.outcome = "not_modified".to_owned();
            entry.bytes = Some(0);
            entry.sha256 = None;
            entry.consecutive_failures = 0;
            entry.cooldown_until = None;
            entry.retry_after_until = None;
        }
        301 | 302 | 303 | 307 | 308 => {
            // Never auto-follow! Only the feed's one declared hop, or an exact allow-listed target polled
            // later, may be requested next.
            entry.sha256 = None;
            let location = resp.location.as_deref();
            if let Some(hop) = location.filter(|loc| {
                hop_allowed && feed.redirect_hop.as_deref().is_some_and(|base| is_allowed_redirect_hop(base, loc))
            }) {
                entry.outcome = OUTCOME_REDIRECT_HOP.to_owned();
                return Ok(Some(hop.to_owned()));
            }
            let target_on_allowlist = location.is_some_and(|loc| manifest.feeds.values().any(|f| f.url == loc));
            entry.outcome = if target_on_allowlist {
                "skipped{redirect_allowlisted}".to_owned()
            } else {
                "refused{redirect_offlist}".to_owned()
            };
        }
        401 | 403 => {
            entry.outcome = "refused{342 AccessControlPresent}".to_owned();
            entry.refusal_code = Some(REFUSAL_ACCESS_CONTROL);
            entry.sha256 = None;
        }
        429 | 503 => {
            entry.consecutive_failures = prior_failures.saturating_add(1);
            let ra_secs = resp
                .retry_after
                .as_deref()
                .and_then(parse_retry_after_header);
            let wait = compute_backoff_secs(
                hb.backoff_w0_secs,
                hb.backoff_wmax_secs,
                entry.consecutive_failures,
                ra_secs,
                opts.jitter_seed,
                entry.seq,
            );
            let until = format_rfc3339_utc_secs(opts.now_epoch + wait as i64);
            entry.cooldown_until = Some(until.clone());
            if let Some(ra) = ra_secs {
                entry.retry_after_until =
                    Some(format_rfc3339_utc_secs(opts.now_epoch + ra as i64));
            }
            entry.outcome = format!("gap{{http_{}}}", resp.status);
            entry.sha256 = None;
        }
        200 => {
            // Check Content-Length completeness FIRST.
            if let Some(cl) = resp.content_length
                && (resp.body.len() as u64) != cl
            {
                entry.outcome = "gap{incomplete}".to_owned();
                entry.sha256 = None;
                return Ok(None);
            }
            // Check expected_bytes if pinned by feed spec (e.g. RM26-6 workbooks).
            if let Some(expected) = feed.expected_bytes
                && (resp.body.len() as u64) != expected
            {
                entry.outcome = "gap{length_mismatch}".to_owned();
                entry.sha256 = None;
                return Ok(None);
            }
            let (obj_sha256, _path) = store_immutable_object(capture_dir, &feed.id, &resp.body)?;
            entry.sha256 = Some(obj_sha256.clone());
            entry.last_object_sha256 = Some(obj_sha256);
            entry.outcome = "captured".to_owned();
            entry.consecutive_failures = 0;
            entry.cooldown_until = None;
            entry.retry_after_until = None;
        }
        other => {
            entry.consecutive_failures = prior_failures.saturating_add(1);
            entry.outcome = format!("gap{{http_{other}}}");
            entry.sha256 = None;
        }
    }
    Ok(None)
}

/// Requests the one hop a 3xx named (owner decision of 2026-12-26, BD-232) as its own logged request, in the
/// same poll: terms and robots are checked for the hop's path, the host budget and rate are replayed after
/// the first request, only the hop sends the feed's validators, and a second redirect is never followed.
fn follow_redirect_hop(
    ctx: &ResponseContext<'_>,
    terms: Option<&TermsReading>,
    client_version: &str,
    state: &FeedState,
    first: &CaptureLogEntry,
    first_line_sha256: String,
    hop_url: &str,
) -> Result<PollResult, String> {
    let ResponseContext { manifest, feed, opts, capture_dir, .. } = *ctx;
    let log_path = feed_log_path(capture_dir, &feed.id)?;
    let admission = compute_host_admission(capture_dir, manifest, &feed.host, opts.now_epoch)?;
    let entry_context = CaptureEntryContext {
        manifest,
        feed_id: &feed.id,
        host: &feed.host,
        url: hop_url,
        terms_sha256: first.terms_sha256.as_deref(),
        client_version,
        now_str: &first.started_at,
        budget: admission.remaining_budget,
        jitter_seed: opts.jitter_seed,
    };
    let mut hop = make_base_entry("request", first.seq + 1, Some(first_line_sha256), &entry_context);
    hop.consecutive_failures = first.consecutive_failures;
    hop.cooldown_until = first.cooldown_until.clone();
    hop.retry_after_until = first.retry_after_until.clone();
    hop.slot = first.slot.clone();
    hop.last_object_sha256 = first.last_object_sha256.clone();

    let url = parse_url(hop_url)?;
    if let Err(refusal) = check_terms_and_robots(terms, &url, &manifest.client.user_agent, opts.now_epoch) {
        hop.outcome = refusal.outcome;
        hop.refusal_code = refusal.code;
    } else if admission.remaining_budget == 0 || !admission.rate_available {
        hop.outcome = "refused{345 HostBudgetExceeded}".to_owned();
        hop.refusal_code = Some(REFUSAL_HOST_BUDGET_EXCEEDED);
    } else {
        hop.budget_after = admission.remaining_budget - 1;
        let send_etag = if feed.conditional_get { state.last_etag.as_deref() } else { None };
        let send_lm = if feed.conditional_get { state.last_modified.as_deref() } else { None };
        let resp = execute_pinned_curl(&manifest.client, hop_url, send_etag, send_lm, None, &capture_dir.join(".tmp"))?;
        let hop_ctx = ResponseContext { prior_failures: first.consecutive_failures, ..*ctx };
        classify_response(&hop_ctx, resp, &mut hop, false)?;
    }
    append_log_entry(&log_path, &hop)?;
    Ok(PollResult {
        entry: hop,
        request_sent: true,
    })
}

/// Records an explicit missed-slot `gap{missed_slot}` entry (Acceptance 1).
pub(crate) fn record_missed_slot(
    manifest: &CaptureManifest,
    capture_dir: &Path,
    feed_id: &str,
    slot_utc: &str,
    now_epoch: i64,
    jitter_seed: u64,
) -> Result<CaptureLogEntry, String> {
    parse_rfc3339_utc_secs(slot_utc)?;
    let client_version = verify_client_executable(&manifest.client)?;
    let feed = manifest
        .feeds
        .get(feed_id)
        .ok_or_else(|| format!("unknown feed `{feed_id}`"))?;
    let log_path = feed_log_path(capture_dir, &feed.id)?;
    let (entries, last_hash) = read_and_verify_chain(&log_path)?;
    let state = derive_feed_state(&entries, last_hash);
    if state.fenced || state.drain_pending {
        return Err(format!("capture_fenced: cannot schedule a missed slot for `{feed_id}` after fencing began"));
    }
    let now_str = format_rfc3339_utc_secs(now_epoch);
    let budget = compute_host_remaining_budget(capture_dir, manifest, &feed.host, now_epoch)?;

    let entry_context = CaptureEntryContext {
        manifest,
        feed_id: &feed.id,
        host: &feed.host,
        url: &feed.url,
        terms_sha256: None,
        client_version: &client_version,
        now_str: &now_str,
        budget,
        jitter_seed,
    };
    let mut entry = make_base_entry("gap", state.next_seq, state.last_line_sha256, &entry_context);
    entry.outcome = "gap{missed_slot}".to_owned();
    entry.slot = Some(slot_utc.to_owned());
    entry.consecutive_failures = state.consecutive_failures;
    entry.cooldown_until = state.cooldown_until;
    entry.retry_after_until = state.retry_after_until;
    entry.last_object_sha256 = state.last_object_sha256;
    append_log_entry(&log_path, &entry)?;
    Ok(entry)
}

/// Step 1 of fence: records `fence_requested` (stops scheduling new requests; leaves drain open
/// so tests can simulate a crash/restart during drain before completing steps 2–4).
pub(crate) fn request_fence(
    manifest: &CaptureManifest,
    capture_dir: &Path,
    feed_id: &str,
    now_epoch: i64,
    jitter_seed: u64,
) -> Result<CaptureLogEntry, String> {
    let client_version = verify_client_executable(&manifest.client)?;
    let feed = manifest
        .feeds
        .get(feed_id)
        .ok_or_else(|| format!("unknown feed `{feed_id}`"))?;
    let log_path = feed_log_path(capture_dir, &feed.id)?;
    let (entries, last_hash) = read_and_verify_chain(&log_path)?;
    let state = derive_feed_state(&entries, last_hash);
    if state.fenced {
        return Err(format!("feed `{feed_id}` is already fenced"));
    }
    if state.drain_pending {
        validate_capture_receipts(&entries, feed_id, Some(manifest), false)?;
        return entries.iter().rev().find(|e| e.event == "fence_requested")
            .cloned().ok_or_else(|| "draining feed has no fence request".to_owned());
    }
    let now_str = format_rfc3339_utc_secs(now_epoch);
    let budget = compute_host_remaining_budget(capture_dir, manifest, &feed.host, now_epoch)?;

    let entry_context = CaptureEntryContext {
        manifest,
        feed_id: &feed.id,
        host: &feed.host,
        url: &feed.url,
        terms_sha256: None,
        client_version: &client_version,
        now_str: &now_str,
        budget,
        jitter_seed,
    };
    let mut entry = make_base_entry("fence_requested", state.next_seq, state.last_line_sha256, &entry_context);
    entry.outcome = "skipped{fence_requested}".to_owned();
    entry.consecutive_failures = state.consecutive_failures;
    entry.cooldown_until = state.cooldown_until;
    entry.retry_after_until = state.retry_after_until;
    entry.slot = state.last_slot;
    entry.last_object_sha256 = state.last_object_sha256;
    append_log_entry(&log_path, &entry)?;
    Ok(entry)
}

/// Completes fence steps 1 (if not already open), 2 (drain / in-flight timeout), 3 (freeze cursor),
/// and 4 (`fenced`). Safe on restart during drain: never sends a new request!
pub(crate) fn complete_fence_drain_and_freeze(
    manifest: &CaptureManifest,
    capture_dir: &Path,
    feed_id: &str,
    now_epoch: i64,
    jitter_seed: u64,
    record_inflight_timeout: bool,
) -> Result<CaptureLogEntry, String> {
    let client_version = verify_client_executable(&manifest.client)?;
    let feed = manifest
        .feeds
        .get(feed_id)
        .ok_or_else(|| format!("unknown feed `{feed_id}`"))?;
    let log_path = feed_log_path(capture_dir, &feed.id)?;
    let (mut entries, mut last_hash) = read_and_verify_chain(&log_path)?;
    validate_capture_receipts(&entries, feed_id, Some(manifest), false)?;
    let mut state = derive_feed_state(&entries, last_hash.clone());
    if state.fenced {
        return entries
            .iter().rev().find(|e| e.event == "fenced")
            .cloned()
            .ok_or_else(|| "fenced feed has empty log".to_owned());
    }

    let now_str = format_rfc3339_utc_secs(now_epoch);
    let cursor_written = entries.last().is_some_and(|e| e.event == "cursor");
    let budget = if cursor_written {
        entries.last().expect("frozen cursor").budget_after
    } else {
        compute_host_remaining_budget(capture_dir, manifest, &feed.host, now_epoch)?
    };

    let entry_context = CaptureEntryContext {
        manifest,
        feed_id: &feed.id,
        host: &feed.host,
        url: &feed.url,
        terms_sha256: None,
        client_version: &client_version,
        now_str: &now_str,
        budget,
        jitter_seed,
    };

    // Step 1: if fence_requested not yet recorded, append it now.
    if !state.drain_pending {
        let mut req_entry = make_base_entry("fence_requested", state.next_seq, last_hash, &entry_context);
        req_entry.outcome = "skipped{fence_requested}".to_owned();
        req_entry.consecutive_failures = state.consecutive_failures;
        req_entry.cooldown_until = state.cooldown_until.clone();
        req_entry.retry_after_until = state.retry_after_until.clone();
        req_entry.slot = state.last_slot.clone();
        req_entry.last_object_sha256 = state.last_object_sha256.clone();
        last_hash = Some(append_log_entry(&log_path, &req_entry)?);
        entries.push(req_entry);
        state = derive_feed_state(&entries, last_hash.clone());
    }

    // Step 2: drain outcome (if interrupted during in-flight drain, log `gap{in_flight_timeout}`
    // without issuing any new request).
    if record_inflight_timeout && !cursor_written
        && !entries.last().is_some_and(|e| e.event == "gap" && e.outcome == "gap{in_flight_timeout}")
    {
        let mut drain_entry = make_base_entry("gap", state.next_seq, last_hash, &entry_context);
        drain_entry.outcome = "gap{in_flight_timeout}".to_owned();
        drain_entry.consecutive_failures = state.consecutive_failures;
        drain_entry.cooldown_until = state.cooldown_until.clone();
        drain_entry.retry_after_until = state.retry_after_until.clone();
        drain_entry.slot = state.last_slot.clone();
        drain_entry.last_object_sha256 = state.last_object_sha256.clone();
        last_hash = Some(append_log_entry(&log_path, &drain_entry)?);
        entries.push(drain_entry);
        state = derive_feed_state(&entries, last_hash.clone());
    }

    // Preserve a cursor fsynced before a crash, including its original window's budget.
    if !cursor_written {
        let mut cursor_entry = make_base_entry("cursor", state.next_seq, last_hash, &entry_context);
    cursor_entry.outcome = "skipped{cursor_frozen}".to_owned();
    cursor_entry.consecutive_failures = state.consecutive_failures;
    cursor_entry.cooldown_until = state.cooldown_until.clone();
    cursor_entry.retry_after_until = state.retry_after_until.clone();
    cursor_entry.slot = state.last_slot.clone();
    cursor_entry.last_object_sha256 = state.last_object_sha256.clone();
    last_hash = Some(append_log_entry(&log_path, &cursor_entry)?);
    entries.push(cursor_entry);
        state = derive_feed_state(&entries, last_hash.clone());
    }

    // Step 4: append `fenced` entry.
    let mut fenced_entry = make_base_entry("fenced", state.next_seq, last_hash, &entry_context);
    fenced_entry.outcome = "skipped{fenced}".to_owned();
    fenced_entry.consecutive_failures = state.consecutive_failures;
    fenced_entry.cooldown_until = state.cooldown_until;
    fenced_entry.retry_after_until = state.retry_after_until;
    fenced_entry.slot = state.last_slot;
    fenced_entry.last_object_sha256 = state.last_object_sha256;
    append_log_entry(&log_path, &fenced_entry)?;
    Ok(fenced_entry)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VerifyReport {
    pub(crate) feed_id: String,
    pub(crate) entries_verified: usize,
    pub(crate) objects_verified: usize,
    pub(crate) fenced: bool,
    pub(crate) last_line_sha256: Option<String>,
    pub(crate) final_cursor: Option<CaptureLogEntry>,
}

/// Verifies that an HTTP-request capture log entry carries a genuine, policy-compliant
/// observed external client execution record (Item 4 / BDF-034).
pub(crate) fn validate_observed_curl_exec(
    entry: &CaptureLogEntry,
    client: &ClientPin,
    post_body: Option<&str>,
) -> Result<(), String> {
    if entry.method != if post_body.is_some() { "POST" } else { "GET" } {
        return Err(format!(
            "client_exec_method_mismatch at seq {}: logged method `{}` differs from the feed's pinned request",
            entry.seq, entry.method
        ));
    }
    let Some(exec) = entry.client_exec.as_ref() else {
        return Err(format!(
            "client_exec_missing at seq {}: HTTP capture entry has no observed external client execution record",
            entry.seq
        ));
    };
    if exec.bin != client.name {
        return Err(format!(
            "client_exec_bin_mismatch at seq {}: observed bin `{}`, expected `{}`",
            entry.seq, exec.bin, client.name
        ));
    }
    if exec.bin_digest != client.executable_blake3 {
        return Err(format!(
            "client_exec_digest_mismatch at seq {}: observed bin_digest `{}`, expected `{}`",
            entry.seq, exec.bin_digest, client.executable_blake3
        ));
    }
    if exec.argv.iter().any(|a| a == "--location" || a == "-L") {
        return Err(format!(
            "client_exec_forbidden_location_flag at seq {}: observed argv enables automatic redirects",
            entry.seq
        ));
    }
    if !exec.argv.iter().any(|a| a == "--no-location") {
        return Err(format!(
            "client_exec_missing_no_location at seq {}: observed argv omitted `--no-location`",
            entry.seq
        ));
    }
    if !exec.argv.iter().any(|a| a == "--silent") || !exec.argv.iter().any(|a| a == "--show-error") {
        return Err(format!(
            "client_exec_missing_quiet_flags at seq {}: observed argv omitted `--silent`/`--show-error`",
            entry.seq
        ));
    }
    let expected_ae = format!("Accept-Encoding: {}", client.accept_encoding);
    if !exec
        .argv
        .windows(2)
        .any(|w| w[0] == "-H" && w[1] == expected_ae)
    {
        return Err(format!(
            "client_exec_missing_accept_encoding at seq {}: observed argv omitted `-H {expected_ae}`",
            entry.seq
        ));
    }
    if !exec
        .argv
        .windows(2)
        .any(|w| w[0] == "-A" && w[1] == client.user_agent)
    {
        return Err(format!(
            "client_exec_missing_user_agent at seq {}: observed argv omitted pinned `-A` user agent",
            entry.seq
        ));
    }
    let url_ok = exec.argv.len() >= 2
        && exec.argv[exec.argv.len() - 2] == "--"
        && exec.argv[exec.argv.len() - 1] == entry.url;
    if !url_ok {
        return Err(format!(
            "client_exec_url_mismatch at seq {}: observed argv tail does not match `-- {}`",
            entry.seq, entry.url
        ));
    }
    if (entry.outcome == "captured" || entry.outcome == "not_modified")
        && (exec.exit != Some(0) || exec.signal.is_some())
    {
        return Err(format!(
            "client_exec_nonzero_exit at seq {}: exit={:?} signal={:?}",
            entry.seq, exec.exit, exec.signal
        ));
    }
    // Presence checks alone do not bind an invocation: an extra --url,
    // --config, --retry or later override can change the admitted request.
    // Reconstruct the exact builder output, allowing only its two conditional
    // headers and its per-request output paths to vary.
    let argument_after = |flag: &str| exec.argv.windows(2)
        .find(|pair| pair[0] == flag).map(|pair| pair[1].as_str());
    let header_value = |prefix: &str| exec.argv.windows(2)
        .filter(|pair| pair[0] == "-H")
        .find_map(|pair| pair[1].strip_prefix(prefix));
    let Some(header_path) = argument_after("-D").filter(|s| !s.is_empty()) else {
        return Err(format!("client_exec_profile_drift at seq {}: missing header path", entry.seq));
    };
    let Some(body_path) = argument_after("-o").filter(|s| !s.is_empty()) else {
        return Err(format!("client_exec_profile_drift at seq {}: missing body path", entry.seq));
    };
    let expected = pinned_request_command(
        client, &entry.url, header_value("If-None-Match: "),
        header_value("If-Modified-Since: "), post_body, Path::new(header_path), Path::new(body_path),
    )?;
    let expected_argv: Vec<String> = expected.get_args()
        .map(|arg| arg.to_string_lossy().into_owned()).collect();
    if exec.argv != expected_argv {
        return Err(format!(
            "client_exec_profile_drift at seq {}: observed argv differs from the pinned request profile",
            entry.seq
        ));
    }
    Ok(())
}

/// Verifies a feed's capture log hash chain, every captured object's exact SHA-256 on disk,
/// observed external client invocation receipts, and (when `check_handoff = true`) BD-050
/// handoff readiness:
/// - feed is fenced with a frozen `cursor` entry immediately preceding `fenced`
/// - no live HTTP capture or mutating event occurs after `fenced`
/// - frozen `cursor` carries exact feed id, last captured object SHA-256, failure count, and host budget
/// - every entry's client executable SHA-256/BLAKE3 and profile SHA-256 match the manifest
/// - pinned local client executable verifies cleanly against the manifest
pub(crate) fn verify_feed_capture(
    capture_dir: &Path,
    feed_id: &str,
    manifest: Option<&CaptureManifest>,
    check_handoff: bool,
) -> Result<VerifyReport, String> {
    let log_path = feed_log_path(capture_dir, feed_id)?;
    let (entries, last_hash) = read_and_verify_chain(&log_path)?;
    let obj_dir = feed_objects_dir(capture_dir, feed_id)?;

    let mut verified_objs = BTreeSet::new();
    let mut final_cursor: Option<CaptureLogEntry> = None;
    let mut cursor_seq: Option<u64> = None;
    let mut fenced_entry: Option<CaptureLogEntry> = None;
    let mut fenced_seq: Option<u64> = None;
    let mut last_captured_sha256: Option<String> = None;
    let mut pre_fence_consecutive_failures: u32 = 0;

    if check_handoff {
        let Some(m) = manifest else {
            return Err("handoff_verify: --manifest is required for handoff verification".to_owned());
        };
        verify_client_executable(&m.client)?;
    }

    for e in &entries {
        if let Some(m) = manifest {
            if e.client_executable_sha256 != m.client.executable_sha256 {
                return Err(format!(
                    "handoff_client_pin_mismatch (executable_sha256) at seq {}: receipt client sha256 does not match manifest",
                    e.seq
                ));
            }
            if e.client_executable_blake3 != m.client.executable_blake3 {
                return Err(format!(
                    "handoff_client_pin_mismatch (executable_blake3) at seq {}: receipt client blake3 does not match manifest",
                    e.seq
                ));
            }
            if e.client_profile_sha256 != m.client.profile_sha256 {
                return Err(format!(
                    "handoff_client_profile_drift at seq {}: receipt profile_sha256 does not match manifest",
                    e.seq
                ));
            }
            if e.outcome == "captured" || e.outcome == "not_modified" || e.status.is_some() {
                let post_body = m.feeds.get(feed_id).and_then(|f| f.post_body.as_deref());
                validate_observed_curl_exec(e, &m.client, post_body)?;
            }
        }

        if let Some(fs) = fenced_seq {
            if e.event == "cursor" {
                return Err(format!(
                    "handoff_cursor_after_fence at seq {}: `cursor` appeared after `fenced` at seq {fs}",
                    e.seq
                ));
            }
            let allowed_post_fence = e.event == "request"
                && e.outcome == "refused{fenced}"
                && e.status.is_none()
                && e.sha256.is_none()
                && e.client_exec.is_none();
            if !allowed_post_fence {
                return Err(format!(
                    "handoff_activity_after_fence at seq {}: forbidden post-fence entry event=`{}` outcome=`{}` after `fenced` at seq {fs}",
                    e.seq, e.event, e.outcome
                ));
            }
        }

        if e.outcome == "captured" {
            let Some(sha) = e.sha256.as_deref() else {
                return Err(format!(
                    "capture_missing_sha256 at seq {}: captured entry has null sha256",
                    e.seq
                ));
            };
            if !is_valid_sha256_digest(sha) {
                return Err(format!(
                    "capture_invalid_sha256 at seq {}: `{sha}`",
                    e.seq
                ));
            }
            let hex = sha.strip_prefix("sha256:").expect("validated SHA-256 prefix");
            let obj_path = obj_dir.join(hex);
            let bytes = fs::read(&obj_path).map_err(|err| {
                format!(
                    "capture_object_missing at seq {} ({}): {err}",
                    e.seq,
                    obj_path.display()
                )
            })?;
            let actual = sha256::prefixed_digest(&bytes);
            if actual != sha {
                return Err(format!(
                    "capture_object_corrupt at seq {}: expected `{sha}`, observed `{actual}`",
                    e.seq
                ));
            }
            if let Some(logged_len) = e.bytes
                && logged_len != bytes.len() as u64
            {
                return Err(format!(
                    "capture_object_size_mismatch at seq {}: logged {logged_len}, actual {}",
                    e.seq,
                    bytes.len()
                ));
            }
            verified_objs.insert(hex.to_owned());
            if fenced_seq.is_none() {
                last_captured_sha256 = Some(sha.to_owned());
            }
        }

        if fenced_seq.is_none() && e.event == "request" {
            if e.outcome == "captured" || e.outcome == "not_modified" {
                pre_fence_consecutive_failures = 0;
            } else {
                pre_fence_consecutive_failures = e.consecutive_failures;
            }
        }

        if e.event == "cursor" {
            cursor_seq = Some(e.seq);
            final_cursor = Some(e.clone());
        }
        if e.event == "fenced" {
            let Some(cs) = cursor_seq else {
                return Err(format!(
                    "handoff_cursor_after_fence at seq {}: `fenced` appeared before any frozen `cursor`",
                    e.seq
                ));
            };
            if cs + 1 != e.seq {
                return Err(format!(
                    "handoff_cursor_order at seq {}: `cursor` at seq {cs} must immediately precede `fenced`",
                    e.seq
                ));
            }
            fenced_seq = Some(e.seq);
            fenced_entry = Some(e.clone());
        }
    }

    let fenced = fenced_seq.is_some();
    if check_handoff {
        let Some(fs) = fenced_seq else {
            return Err(format!("handoff_not_fenced: feed `{feed_id}` has no `fenced` entry"));
        };
        let Some(cur) = final_cursor.as_ref() else {
            return Err(format!("handoff_no_cursor: feed `{feed_id}` has no frozen `cursor` entry"));
        };
        let Some(cs) = cursor_seq else {
            return Err(format!("handoff_no_cursor: feed `{feed_id}` has no frozen `cursor` seq"));
        };
        if cs >= fs {
            return Err(format!(
                "handoff_cursor_after_fence: cursor seq {cs} must precede fenced seq {fs}"
            ));
        }
        if cur.feed != feed_id {
            return Err(format!(
                "handoff_cursor_feed_mismatch: cursor feed `{}` != `{feed_id}`",
                cur.feed
            ));
        }
        if cur.last_object_sha256 != last_captured_sha256 {
            return Err(format!(
                "handoff_cursor_object_mismatch: cursor last_object_sha256 {:?} != last captured {:?}",
                cur.last_object_sha256, last_captured_sha256
            ));
        }
        if cur.consecutive_failures != pre_fence_consecutive_failures {
            return Err(format!(
                "handoff_cursor_failures_mismatch: cursor consecutive_failures {} != {}",
                cur.consecutive_failures, pre_fence_consecutive_failures
            ));
        }
        if cur.budget_before != cur.budget_after {
            return Err(format!(
                "handoff_cursor_budget_mismatch: cursor must not spend budget (before={}, after={})",
                cur.budget_before, cur.budget_after
            ));
        }
        if let Some(m) = manifest {
            let feed_spec = m
                .feeds
                .get(feed_id)
                .ok_or_else(|| format!("handoff_verify: unknown feed `{feed_id}` in manifest"))?;
            let host_cap = m.host_budgets.get(&feed_spec.host)
                .ok_or_else(|| format!("missing host budget for `{}`", feed_spec.host))?.window_cap;
            if cur.budget_after > host_cap {
                return Err(format!(
                    "handoff_cursor_budget_mismatch: cursor budget_after {} exceeds host cap {host_cap}",
                    cur.budget_after
                ));
            }
            let cursor_epoch = parse_rfc3339_utc_secs(&cur.started_at)?;
            let expected_budget = compute_host_remaining_budget_as_of(
                capture_dir,
                m,
                &feed_spec.host,
                cursor_epoch,
                true,
            )?;
            if cur.budget_after != expected_budget {
                return Err(format!(
                    "handoff_cursor_budget_mismatch: cursor budget_after {} != expected remaining host budget {expected_budget}",
                    cur.budget_after
                ));
            }
        }
        if let Some(fe) = fenced_entry.as_ref()
            && (fe.last_object_sha256 != cur.last_object_sha256 || fe.budget_after != cur.budget_after)
        {
            return Err(format!(
                "handoff_fenced_cursor_mismatch: fenced entry disagrees with frozen cursor at seq {}",
                cur.seq
            ));
        }
    }

    validate_capture_receipts(&entries, feed_id, manifest, check_handoff)?;

    Ok(VerifyReport {
        feed_id: feed_id.to_owned(),
        entries_verified: entries.len(),
        objects_verified: verified_objs.len(),
        fenced,
        last_line_sha256: last_hash,
        final_cursor,
    })
}

// ============================================================================
// Std-only Loopback HTTP/1.1 Fixture Server (127.0.0.1 ONLY, test profile only)
// ============================================================================

struct FixtureServerState {
    fixtures_dir: PathBuf,
    hits: Mutex<BTreeMap<String, u64>>,
    shutdown: AtomicBool,
}

fn read_fixture_file(fixtures_dir: &Path, name: &str) -> Vec<u8> {
    if !is_safe_rel(name) {
        return Vec::new();
    }
    fs::read(fixtures_dir.join(name)).unwrap_or_default()
}

fn is_safe_rel(name: &str) -> bool {
    let p = Path::new(name);
    !p.is_absolute() && p.components().all(|c| matches!(c, Component::Normal(_)))
}

fn handle_fixture_connection(mut stream: TcpStream, state: &Arc<FixtureServerState>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() || request_line.is_empty() {
        return;
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("GET").to_owned();
    let target = parts.next().unwrap_or("/").to_owned();

    let mut req_headers: BTreeMap<String, String> = BTreeMap::new();
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let trimmed = line.trim_end_matches(&['\r', '\n'][..]);
                if trimmed.is_empty() {
                    break;
                }
                if let Some((k, v)) = trimmed.split_once(':') {
                    req_headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
                }
            }
        }
    }
    // A request body (the pinned-POST route) is read up to a small cap; GETs carry none.
    let body_len = req_headers
        .get("content-length")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0)
        .min(MAX_POST_BODY_BYTES);
    let mut req_body = vec![0u8; body_len];
    if body_len > 0 && reader.read_exact(&mut req_body).is_err() {
        req_body.clear();
    }
    let authority = req_headers.get("host").cloned().unwrap_or_else(|| "127.0.0.1".to_owned());

    if target == "/__shutdown" {
        state.shutdown.store(true, Ordering::SeqCst);
        let resp = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok";
        let _ = stream.write_all(resp.as_bytes());
        return;
    }

    if target == "/__hits" {
        let map = state.hits.lock().map(|g| g.clone()).unwrap_or_default();
        let pairs: Vec<String> = map
            .iter()
            .map(|(k, v)| format!("{}:{v}", json_lite::escape_str(k)))
            .collect();
        let body = format!("{{{}}}", pairs.join(","));
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = stream.write_all(resp.as_bytes());
        return;
    }

    // Record hit count for every real fixture route!
    if let Ok(mut guard) = state.hits.lock() {
        *guard.entry(target.clone()).or_insert(0) += 1;
    }

    let if_none_match = req_headers.get("if-none-match").map(String::as_str);

    match (method.as_str(), target.as_str()) {
        ("GET", "/api/rssfeed") => {
            if if_none_match == Some("\"rss-20261127\"") {
                let resp = "HTTP/1.1 304 Not Modified\r\nETag: \"rss-20261127\"\r\nConnection: close\r\n\r\n";
                let _ = stream.write_all(resp.as_bytes());
                return;
            }
            let body = read_fixture_file(&state.fixtures_dir, "ecollection-rss-2026-11-27-shape.xml");
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/rss+xml\r\nETag: \"rss-20261127\"\r\nLast-Modified: Thu, 27 Nov 2026 12:00:00 GMT\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(hdr.as_bytes());
            let _ = stream.write_all(&body);
        }
        ("GET", "/eLibraryWebAPI/api/File/GetFileListFromP8/20251120-3018") => {
            let body = read_fixture_file(&state.fixtures_dir, "elibrary-filelist-20251120-3018.json");
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(hdr.as_bytes());
            let _ = stream.write_all(&body);
        }
        ("GET", "/eLibraryWebAPI/api/File/GetFileListFromP8/20260424-4000") => {
            let body = read_fixture_file(&state.fixtures_dir, "elibrary-filelist-20260424-4000.json");
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(hdr.as_bytes());
            let _ = stream.write_all(&body);
        }
        ("GET", "/open/energy/throughput-capacity/tcpl-mainline-throughput-and-capacity.csv") => {
            if if_none_match == Some("\"cer-tcpl-v1\"") {
                let resp = "HTTP/1.1 304 Not Modified\r\nETag: \"cer-tcpl-v1\"\r\nConnection: close\r\n\r\n";
                let _ = stream.write_all(resp.as_bytes());
                return;
            }
            let body = read_fixture_file(&state.fixtures_dir, "cer-tcpl-mainline.csv");
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/csv\r\nETag: \"cer-tcpl-v1\"\r\nLast-Modified: Wed, 30 Sep 2026 00:00:00 GMT\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(hdr.as_bytes());
            let _ = stream.write_all(&body);
        }
        ("GET", "/open/energy/throughput-capacity/foothills-throughput-and-capacity.csv") => {
            let body = read_fixture_file(&state.fixtures_dir, "cer-foothills.csv");
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/csv\r\nETag: \"cer-foothills-v1\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(hdr.as_bytes());
            let _ = stream.write_all(&body);
        }
        ("GET", "/open/energy/throughput-capacity/alliance-throughput-and-capacity.csv") => {
            let body = read_fixture_file(&state.fixtures_dir, "cer-alliance.csv");
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/csv\r\nETag: \"cer-alliance-v1\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(hdr.as_bytes());
            let _ = stream.write_all(&body);
        }
        ("GET", "/open/energy/throughput-capacity/keystone-throughput-and-capacity.csv") => {
            let body = read_fixture_file(&state.fixtures_dir, "cer-keystone.csv");
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/csv\r\nETag: \"cer-keystone-v1\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(hdr.as_bytes());
            let _ = stream.write_all(&body);
        }
        ("GET", "/open/energy/throughput-capacity/apportionment.csv") => {
            let body = read_fixture_file(&state.fixtures_dir, "cer-apportionment.csv");
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/csv\r\nETag: \"cer-apportionment-v1\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(hdr.as_bytes());
            let _ = stream.write_all(&body);
        }
        ("GET", "/ngs/wngsr.csv") => {
            let body = read_fixture_file(&state.fixtures_dir, "eia-wngsr.csv");
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/csv\r\nETag: \"eia-wngsr-v1\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(hdr.as_bytes());
            let _ = stream.write_all(&body);
        }
        ("GET", "/redirect-offlist") => {
            let resp = "HTTP/1.1 302 Found\r\nLocation: https://offlist.example.invalid/evil\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = stream.write_all(resp.as_bytes());
        }
        ("GET", "/truncated") => {
            // Advertise 1000 bytes, transmit only 600, then close TCP stream.
            let hdr = "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: 1000\r\nConnection: close\r\n\r\n";
            let partial = vec![b'X'; 600];
            let _ = stream.write_all(hdr.as_bytes());
            let _ = stream.write_all(&partial);
            let _ = stream.flush();
        }
        ("GET", "/length-mismatch") => {
            let body = b"short-workbook-fixture-bytes-not-1108256!!";
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(hdr.as_bytes());
            let _ = stream.write_all(body);
        }
        ("GET", "/retry-after-503") => {
            let resp = "HTTP/1.1 503 Service Unavailable\r\nRetry-After: 120\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = stream.write_all(resp.as_bytes());
        }
        ("GET", "/auth-wall") => {
            let resp = "HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = stream.write_all(resp.as_bytes());
        }
        ("GET", "/slow-inflight") => {
            thread::sleep(Duration::from_millis(200));
            let body = b"slow-inflight-completed";
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(hdr.as_bytes());
            let _ = stream.write_all(body);
        }
        ("GET", "/disallowed/secret.csv") => {
            let body = b"should-never-be-fetched";
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/csv\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(hdr.as_bytes());
            let _ = stream.write_all(body);
        }
        ("POST", "/download-p8") => {
            // The pinned-POST fixture: only the exact JSON body, sent as JSON, gets the workbook bytes.
            let ok = req_body == FIXTURE_P8_BODY.as_bytes()
                && req_headers.get("content-type").map(String::as_str) == Some(POST_CONTENT_TYPE);
            if ok {
                let hdr = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    FIXTURE_P8_WORKBOOK.len()
                );
                let _ = stream.write_all(hdr.as_bytes());
                let _ = stream.write_all(FIXTURE_P8_WORKBOOK);
            } else {
                let resp = "HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                let _ = stream.write_all(resp.as_bytes());
            }
        }
        // EIA-shaped hop fixtures: a source that 302s to a signed URL on its own host.
        ("GET", "/ngs/hop-source.csv") => fixture_redirect(&mut stream, &format!("http://{authority}{FIXTURE_HOP_TARGET}")),
        ("GET", t) if t == FIXTURE_HOP_TARGET => {
            if if_none_match == Some("\"eia-hop-v1\"") {
                let resp = "HTTP/1.1 304 Not Modified\r\nETag: \"eia-hop-v1\"\r\nConnection: close\r\n\r\n";
                let _ = stream.write_all(resp.as_bytes());
            } else {
                let body = read_fixture_file(&state.fixtures_dir, "eia-wngsr.csv");
                let hdr = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/csv\r\nETag: \"eia-hop-v1\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(hdr.as_bytes());
                let _ = stream.write_all(&body);
            }
        }
        ("GET", "/ngs/hop-wrong-path.csv") => {
            fixture_redirect(&mut stream, &format!("http://{authority}/secure/ngs/other.csv?Policy=p1"));
        }
        ("GET", "/ngs/hop-again.csv") => {
            fixture_redirect(&mut stream, &format!("http://{authority}/secure/ngs/again.csv?x=1"));
        }
        ("GET", "/secure/ngs/again.csv?x=1") => {
            fixture_redirect(&mut stream, &format!("http://{authority}/secure/ngs/again.csv?x=2"));
        }
        _ => {
            let resp = "HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\nnot found";
            let _ = stream.write_all(resp.as_bytes());
        }
    }
}

/// The loopback fixtures for the pinned POST and the redirect hop (never in the production manifest).
const FIXTURE_P8_BODY: &str = r#"{"fileidLst":["FIXTURE-WB-0001"],"Islegacy":false}"#;
const FIXTURE_P8_WORKBOOK: &[u8] = b"PK\x03\x04 loopback fixture workbook bytes for the pinned POST route";
const FIXTURE_HOP_TARGET: &str = "/secure/ngs/wngsr.csv?Policy=p1&Signature=s1&Key-Pair-Id=K1";

fn fixture_redirect(stream: &mut TcpStream, location: &str) {
    let resp = format!("HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    let _ = stream.write_all(resp.as_bytes());
}

fn run_fixture_server(fixtures_dir: &Path, port_file: &Path) -> Result<(), String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("fixture-server bind failed: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("fixture-server local_addr failed: {e}"))?
        .port();
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("fixture-server set_nonblocking failed: {e}"))?;
    if let Some(parent) = port_file.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| format!("cannot create port-file dir: {e}"))?;
    }
    fs::write(port_file, format!("{port}\n"))
        .map_err(|e| format!("cannot write port file {}: {e}", port_file.display()))?;

    let state = Arc::new(FixtureServerState {
        fixtures_dir: fixtures_dir.to_path_buf(),
        hits: Mutex::new(BTreeMap::new()),
        shutdown: AtomicBool::new(false),
    });

    while !state.shutdown.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _addr)) => {
                let _ = stream.set_nonblocking(false);
                let st = Arc::clone(&state);
                handle_fixture_connection(stream, &st);
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(10));
            }
            Err(e) => return Err(format!("fixture-server accept error: {e}")),
        }
    }
    Ok(())
}

// ============================================================================
// CLI Entry Point (`cargo run -p xtask -- capture <subcommand> ...`)
// ============================================================================

fn print_capture_help() {
    eprintln!("Usage: cargo run -p xtask -- capture <subcommand> [options]");
    eprintln!();
    eprintln!("Subcommands:");
    eprintln!("  validate-manifest [--manifest <p>] [--terms-dir <d>] [--check-client] [--print-profile-sha256]");
    eprintln!("  poll --feed <id> [--manifest <p>] [--terms-dir <d>] [--capture-dir <d>] [--now <utc>] [--jitter-seed <u64>] [--url-override <url>] [--record-missed-slot <utc>]");
    eprintln!("  fence <feed> [--capture-dir <d>] [--manifest <p>] [--now <utc>] [--jitter-seed <u64>] [--request-only] [--simulate-inflight-timeout]");
    eprintln!("  verify --capture-dir <d> --feed <id> [--manifest <p>] [--check-handoff]");
    eprintln!("  sha256 <file|- >");
    eprintln!("  fixture-server --fixtures <d> --port-file <p>");
}

pub fn run(args: &[String]) -> ExitCode {
    let Some((sub, rest)) = args.split_first() else {
        print_capture_help();
        return ExitCode::from(2);
    };
    match sub.as_str() {
        "-h" | "--help" | "help" => {
            print_capture_help();
            ExitCode::SUCCESS
        }
        "sha256" => {
            let Some(path) = rest.first() else {
                eprintln!("capture sha256: requires <file|->");
                return ExitCode::from(2);
            };
            let bytes = if path == "-" {
                let mut buf = Vec::new();
                if let Err(e) = std::io::stdin().read_to_end(&mut buf) {
                    eprintln!("capture sha256: stdin read failed: {e}");
                    return ExitCode::FAILURE;
                }
                buf
            } else {
                match fs::read(path) {
                    Ok(b) => b,
                    Err(e) => {
                        eprintln!("capture sha256: read `{path}` failed: {e}");
                        return ExitCode::FAILURE;
                    }
                }
            };
            println!("{}", sha256::prefixed_digest(&bytes));
            ExitCode::SUCCESS
        }
        "validate-manifest" => cmd_validate_manifest(rest),
        "poll" => cmd_poll(rest),
        "fence" => cmd_fence(rest),
        "verify" => cmd_verify(rest),
        "fixture-server" => cmd_fixture_server(rest),
        other => {
            eprintln!("capture: unknown subcommand `{other}`");
            print_capture_help();
            ExitCode::from(2)
        }
    }
}

fn cmd_validate_manifest(args: &[String]) -> ExitCode {
    let mut manifest_path = PathBuf::from("xtask/capture/feeds.toml");
    let mut terms_dir = PathBuf::from("xtask/capture/terms");
    let mut check_client = false;
    let mut print_profile_sha = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--manifest" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("validate-manifest: --manifest requires a path");
                    return ExitCode::from(2);
                };
                manifest_path = PathBuf::from(v);
            }
            "--terms-dir" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("validate-manifest: --terms-dir requires a path");
                    return ExitCode::from(2);
                };
                terms_dir = PathBuf::from(v);
            }
            "--check-client" => check_client = true,
            "--print-profile-sha256" => print_profile_sha = true,
            other => {
                eprintln!("validate-manifest: unknown arg `{other}`");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }

    let raw = match fs::read(&manifest_path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("validate-manifest: read failed: {e}");
            return ExitCode::FAILURE;
        }
    };
    let manifest = match parse_manifest_bytes(&raw, &manifest_path.display().to_string()) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("validate-manifest: FAIL: {e}");
            return ExitCode::FAILURE;
        }
    };
    if print_profile_sha {
        println!("{}", manifest.client.compute_profile_sha256());
        return ExitCode::SUCCESS;
    }
    if let Err(e) = verify_client_profile(&manifest.client) {
        eprintln!("validate-manifest: FAIL: {e}");
        return ExitCode::FAILURE;
    }
    if check_client && let Err(e) = verify_client_executable(&manifest.client) {
        eprintln!("validate-manifest: FAIL: {e}");
        return ExitCode::FAILURE;
    }
    for host in manifest.host_budgets.keys() {
        if let Err(e) = load_terms_reading(&terms_dir, host) {
            eprintln!("validate-manifest: FAIL: {e}");
            return ExitCode::FAILURE;
        }
    }
    println!(
        "{{\"status\":\"ok\",\"manifest_sha256\":{},\"profile_sha256\":{},\"feeds\":{},\"hosts\":{}}}",
        json_lite::escape_str(&manifest.manifest_sha256),
        json_lite::escape_str(&manifest.client.profile_sha256),
        manifest.feeds.len(),
        manifest.host_budgets.len()
    );
    ExitCode::SUCCESS
}

fn cmd_poll(args: &[String]) -> ExitCode {
    let mut manifest_path = PathBuf::from("xtask/capture/feeds.toml");
    let mut terms_dir = PathBuf::from("xtask/capture/terms");
    let mut capture_dir = PathBuf::from("capture");
    let mut feed_id: Option<String> = None;
    let mut now_epoch = now_utc_secs();
    let mut jitter_seed = 232_0001u64;
    let mut url_override: Option<String> = None;
    let mut missed_slot: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--feed" => {
                i += 1;
                feed_id = args.get(i).cloned();
            }
            "--manifest" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    manifest_path = PathBuf::from(v);
                }
            }
            "--terms-dir" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    terms_dir = PathBuf::from(v);
                }
            }
            "--capture-dir" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    capture_dir = PathBuf::from(v);
                }
            }
            "--now" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("capture poll: --now requires RFC 3339 UTC timestamp");
                    return ExitCode::from(2);
                };
                match parse_rfc3339_utc_secs(v) {
                    Ok(t) => now_epoch = t,
                    Err(e) => {
                        eprintln!("capture poll: {e}");
                        return ExitCode::from(2);
                    }
                }
            }
            "--jitter-seed" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("capture poll: --jitter-seed requires u64");
                    return ExitCode::from(2);
                };
                match v.parse::<u64>() {
                    Ok(s) => jitter_seed = s,
                    Err(e) => {
                        eprintln!("capture poll: invalid --jitter-seed: {e}");
                        return ExitCode::from(2);
                    }
                }
            }
            "--url-override" => {
                i += 1;
                url_override = args.get(i).cloned();
            }
            "--record-missed-slot" => {
                i += 1;
                missed_slot = args.get(i).cloned();
            }
            other => {
                eprintln!("capture poll: unknown arg `{other}`");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }

    let Some(feed_id) = feed_id else {
        eprintln!("capture poll: --feed <id> is required");
        return ExitCode::from(2);
    };
    let raw = match fs::read(&manifest_path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("capture poll: read manifest failed: {e}");
            return ExitCode::FAILURE;
        }
    };
    let manifest = match parse_manifest_bytes(&raw, &manifest_path.display().to_string()) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("capture poll: FAIL: {e}");
            return ExitCode::FAILURE;
        }
    };

    if let Some(slot) = missed_slot {
        return match record_missed_slot(&manifest, &capture_dir, &feed_id, &slot, now_epoch, jitter_seed)
        {
            Ok(entry) => {
                println!("{}", entry.to_canonical_json_line());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("capture poll: FAIL: {e}");
                ExitCode::FAILURE
            }
        };
    }

    let opts = PollOptions {
        feed_id,
        url_override,
        now_epoch,
        jitter_seed,
        slot_override: None,
    };
    match poll_feed(&manifest, &terms_dir, &capture_dir, &opts) {
        Ok(res) => {
            println!("{}", res.entry.to_canonical_json_line());
            if res.entry.outcome.starts_with("refused{") {
                if !res.request_sent {
                    eprintln!(
                        "capture poll: refused before network dispatch ({})",
                        res.entry.outcome
                    );
                }
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(e) => {
            eprintln!("capture poll: FAIL: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_fence(args: &[String]) -> ExitCode {
    let mut feed_id: Option<String> = None;
    let mut manifest_path = PathBuf::from("xtask/capture/feeds.toml");
    let mut capture_dir = PathBuf::from("capture");
    let mut now_epoch = now_utc_secs();
    let mut jitter_seed = 232_0001u64;
    let mut request_only = false;
    let mut inflight_timeout = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--feed" => {
                i += 1;
                feed_id = args.get(i).cloned();
            }
            "--manifest" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    manifest_path = PathBuf::from(v);
                }
            }
            "--capture-dir" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    capture_dir = PathBuf::from(v);
                }
            }
            "--now" => {
                i += 1;
                if let Some(v) = args.get(i)
                    && let Ok(t) = parse_rfc3339_utc_secs(v)
                {
                    now_epoch = t;
                }
            }
            "--jitter-seed" => {
                i += 1;
                if let Some(v) = args.get(i)
                    && let Ok(s) = v.parse::<u64>()
                {
                    jitter_seed = s;
                }
            }
            "--request-only" => request_only = true,
            "--simulate-inflight-timeout" => inflight_timeout = true,
            arg if !arg.starts_with('-') && feed_id.is_none() => {
                feed_id = Some(arg.to_owned());
            }
            other => {
                eprintln!("capture fence: unknown arg `{other}`");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }

    let Some(feed_id) = feed_id else {
        eprintln!("capture fence: <feed> is required");
        return ExitCode::from(2);
    };
    let raw = match fs::read(&manifest_path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("capture fence: read manifest failed: {e}");
            return ExitCode::FAILURE;
        }
    };
    let manifest = match parse_manifest_bytes(&raw, &manifest_path.display().to_string()) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("capture fence: FAIL: {e}");
            return ExitCode::FAILURE;
        }
    };

    if inflight_timeout && !manifest.client.loopback_test_only {
        eprintln!("capture fence: --simulate-inflight-timeout requires a loopback test manifest");
        return ExitCode::from(2);
    }
    let res = if request_only {
        request_fence(&manifest, &capture_dir, &feed_id, now_epoch, jitter_seed)
    } else {
        complete_fence_drain_and_freeze(
            &manifest,
            &capture_dir,
            &feed_id,
            now_epoch,
            jitter_seed,
            inflight_timeout,
        )
    };
    match res {
        Ok(entry) => {
            println!("{}", entry.to_canonical_json_line());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("capture fence: FAIL: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_verify(args: &[String]) -> ExitCode {
    let mut capture_dir = PathBuf::from("capture");
    let mut feed_id: Option<String> = None;
    let mut manifest_path: Option<PathBuf> = None;
    let mut check_handoff = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--capture-dir" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    capture_dir = PathBuf::from(v);
                }
            }
            "--feed" => {
                i += 1;
                feed_id = args.get(i).cloned();
            }
            "--manifest" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    manifest_path = Some(PathBuf::from(v));
                }
            }
            "--check-handoff" => check_handoff = true,
            other => {
                eprintln!("capture verify: unknown arg `{other}`");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }

    let Some(feed_id) = feed_id else {
        eprintln!("capture verify: --feed <id> is required");
        return ExitCode::from(2);
    };
    let manifest = match manifest_path {
        None => None,
        Some(p) => {
            let raw = match fs::read(&p) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("capture verify: read manifest failed: {e}");
                    return ExitCode::FAILURE;
                }
            };
            match parse_manifest_bytes(&raw, &p.display().to_string()) {
                Ok(m) => Some(m),
                Err(e) => {
                    eprintln!("capture verify: manifest error: {e}");
                    return ExitCode::FAILURE;
                }
            }
        }
    };

    match verify_feed_capture(&capture_dir, &feed_id, manifest.as_ref(), check_handoff) {
        Ok(rep) => {
            let cursor_json = match &rep.final_cursor {
                Some(c) => c.to_canonical_json_line(),
                None => "null".to_owned(),
            };
            println!(
                "{{\"status\":\"ok\",\"feed\":{},\"entries_verified\":{},\"objects_verified\":{},\"fenced\":{},\"last_line_sha256\":{},\"final_cursor\":{}}}",
                json_lite::escape_str(&rep.feed_id),
                rep.entries_verified,
                rep.objects_verified,
                rep.fenced,
                json_lite::opt_str(rep.last_line_sha256.as_deref()),
                cursor_json
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("capture verify: FAIL: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_fixture_server(args: &[String]) -> ExitCode {
    let mut fixtures_dir = PathBuf::from("data/fixtures/bd-232");
    let mut port_file: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--fixtures" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    fixtures_dir = PathBuf::from(v);
                }
            }
            "--port-file" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    port_file = Some(PathBuf::from(v));
                }
            }
            other => {
                eprintln!("capture fixture-server: unknown arg `{other}`");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }
    let Some(port_file) = port_file else {
        eprintln!("capture fixture-server: --port-file <path> is required");
        return ExitCode::from(2);
    };
    match run_fixture_server(&fixtures_dir, &port_file) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("capture fixture-server: FAIL: {e}");
            ExitCode::FAILURE
        }
    }
}

// ============================================================================
// Offline Unit, Property, Metamorphic, and Negative Tests (loopback 127.0.0.1 only)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask sits under workspace root")
            .to_path_buf()
    }

    fn fixtures_dir() -> PathBuf {
        repo_root().join("data/fixtures/bd-232")
    }

    struct TempTestDir(PathBuf);
    impl TempTestDir {
        fn new(label: &str) -> Self {
            let n = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
            let dir = std::env::temp_dir().join(format!(
                "fpline-bd232-{label}-{}-{n}",
                std::process::id()
            ));
            fs::create_dir_all(&dir).expect("create temp test dir");
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for TempTestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    struct RunningFixtureServer {
        port: u16,
        state: Arc<FixtureServerState>,
        handle: Option<thread::JoinHandle<()>>,
    }

    impl RunningFixtureServer {
        fn start() -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
            let port = listener.local_addr().expect("local_addr").port();
            listener.set_nonblocking(true).expect("nonblocking");
            let state = Arc::new(FixtureServerState {
                fixtures_dir: fixtures_dir(),
                hits: Mutex::new(BTreeMap::new()),
                shutdown: AtomicBool::new(false),
            });
            let st_thread = Arc::clone(&state);
            let handle = thread::spawn(move || {
                while !st_thread.shutdown.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let _ = stream.set_nonblocking(false);
                            handle_fixture_connection(stream, &st_thread);
                        }
                        Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => break,
                    }
                }
            });
            Self {
                port,
                state,
                handle: Some(handle),
            }
        }

        fn hits_for(&self, path: &str) -> u64 {
            self.state
                .hits
                .lock()
                .expect("hits lock")
                .get(path)
                .copied()
                .unwrap_or(0)
        }

        fn total_hits(&self) -> u64 {
            self.state.hits.lock().expect("hits lock").values().sum()
        }
    }

    impl Drop for RunningFixtureServer {
        fn drop(&mut self) {
            self.state.shutdown.store(true, Ordering::SeqCst);
            let _ = TcpStream::connect(("127.0.0.1", self.port));
            if let Some(h) = self.handle.take() {
                let _ = h.join();
            }
        }
    }

    fn locate_system_curl() -> (String, String, String, String) {
        let candidates = ["/usr/bin/curl", "/opt/homebrew/bin/curl", "/usr/local/bin/curl"];
        let path = candidates
            .iter()
            .find(|p| Path::new(p).is_file())
            .expect("system curl binary required for loopback fixture tests");
        let bytes = fs::read(path).expect("read curl binary");
        let s256 = sha256::prefixed_digest(&bytes);
        let b3 = blake3::prefixed_digest(&bytes);
        let out = build_curl_command(path)
            .expect("canonical curl allow-list")
            .arg("--version")
            .output()
            .expect("curl --version");
        let ver_line = String::from_utf8_lossy(&out.stdout)
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_owned();
        let ver_prefix = ver_line.split_whitespace().take(2).collect::<Vec<_>>().join(" ");
        ((*path).to_owned(), ver_prefix, s256, b3)
    }

    fn build_loopback_manifest(port: u16, extra_feeds: &[(&str, &str, Option<u64>)]) -> CaptureManifest {
        let (path, ver, s256, b3) = locate_system_curl();
        let mut client = ClientPin {
            name: "curl".to_owned(),
            canonical_path: path,
            expected_version: ver,
            executable_sha256: s256,
            executable_blake3: b3,
            user_agent: "franken-pipelines-bootstrap/0.1 (+https://github.com/Dicklesworthstone/franken_pipelines)".to_owned(),
            profile_id: "loopback-fixture-v1".to_owned(),
            profile_sha256: String::new(),
            allowed_schemes: vec!["http".to_owned()],
            allowed_hosts: vec!["127.0.0.1".to_owned()],
            connect_timeout_secs: 5,
            max_time_secs: 15,
            max_bytes: 16 * 1024 * 1024,
            follow_redirects: false,
            accept_encoding: "identity".to_owned(),
            loopback_test_only: true,
        };
        client.profile_sha256 = client.compute_profile_sha256();

        let mut host_budgets = BTreeMap::new();
        host_budgets.insert(
            "127.0.0.1".to_owned(),
            HostBudget {
                host: "127.0.0.1".to_owned(),
                host_class: "federal_bulk".to_owned(),
                max_rate_millihz: 500,
                burst: 2,
                window: BudgetWindow::Day,
                window_cap: 4,
                backoff_w0_secs: 5,
                backoff_wmax_secs: 3_600,
            },
        );

        let mut feeds = BTreeMap::new();
        feeds.insert(
            "ferc.ecollection.rss".to_owned(),
            FeedSpec {
                id: "ferc.ecollection.rss".to_owned(),
                host: "127.0.0.1".to_owned(),
                url: format!("http://127.0.0.1:{port}/api/rssfeed"),
                cadence: "daily".to_owned(),
                conditional_get: true,
                expected_bytes: None,
                max_retries: 3,
                post_body: None,
                redirect_hop: None,
            },
        );
        for &(fid, route, expected_bytes) in extra_feeds {
            feeds.insert(
                fid.to_owned(),
                FeedSpec {
                    id: fid.to_owned(),
                    host: "127.0.0.1".to_owned(),
                    url: format!("http://127.0.0.1:{port}{route}"),
                    cadence: "daily".to_owned(),
                    conditional_get: true,
                    expected_bytes,
                    max_retries: 3,
                    post_body: None,
                    redirect_hop: None,
                },
            );
        }

        CaptureManifest {
            schema: 1,
            manifest_sha256: sha256::prefixed_digest(format!("loopback-manifest:{port}").as_bytes()),
            client,
            host_budgets,
            feeds,
        }
    }

    fn write_loopback_terms(terms_dir: &Path, read_at: &str, access: &str) {
        fs::create_dir_all(terms_dir).expect("create terms dir");
        let terms_bytes = fs::read(fixtures_dir().join("terms/fixture-terms.txt")).expect("read fixture terms");
        let robots_bytes = fs::read(fixtures_dir().join("terms/fixture-robots.txt")).expect("read fixture robots");
        let content = format!(
            "schema = 1\nhost = \"127.0.0.1\"\nreader_role = \"fixture_author\"\nread_at = \"{read_at}\"\nterms_url = \"http://127.0.0.1/terms\"\nterms_sha256 = \"{}\"\nrobots_sha256 = \"{}\"\nclient_string = \"franken-pipelines-bootstrap/0.1 (+https://github.com/Dicklesworthstone/franken_pipelines)\"\nrobots_disallow = [\"/disallowed/\", \"/*archive/\"]\nautomated_access = \"{access}\"\nlicence_class = \"L0\"\nrequires_key = false\nis_ebb = false\nfixture = true\n",
            sha256::prefixed_digest(&terms_bytes),
            sha256::prefixed_digest(&robots_bytes),
        );
        fs::write(terms_dir.join("127.0.0.1.toml"), content).expect("write loopback terms");
    }

    // ------------------------------------------------------------------------
    // Required BD-232 unit tests (exact names from bead)
    // ------------------------------------------------------------------------

    #[test]
    fn allowlist_exact() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("allowlist");
        let terms_dir = tmp.path().join("terms");
        let cap_dir = tmp.path().join("capture");
        write_loopback_terms(&terms_dir, "2026-11-28T00:00:00Z", "permitted");
        let manifest = build_loopback_manifest(srv.port, &[]);
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();

        // Off-list query-string variant of RSS URL must be refused with 0 hits.
        let res_q = poll_feed(
            &manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "ferc.ecollection.rss".to_owned(),
                url_override: Some(format!("http://127.0.0.1:{}/api/rssfeed?month=11", srv.port)),
                now_epoch: now,
                jitter_seed: 42,
                slot_override: None,
            },
        )
        .expect("refusal logged cleanly");
        assert!(!res_q.request_sent);
        assert_eq!(res_q.entry.outcome, "refused{off_allowlist}");
        assert_eq!(srv.total_hits(), 0);

        // Off-list host URL must also be refused with 0 hits.
        let res_off = poll_feed(
            &manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "ferc.ecollection.rss".to_owned(),
                url_override: Some("https://offlist.example.invalid/feed".to_owned()),
                now_epoch: now,
                jitter_seed: 42,
                slot_override: None,
            },
        )
        .expect("refusal logged cleanly");
        assert!(!res_off.request_sent);
        assert_eq!(res_off.entry.outcome, "refused{off_allowlist}");
        assert_eq!(srv.total_hits(), 0);
    }

    #[test]
    fn redirect_not_followed() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("redirect");
        let terms_dir = tmp.path().join("terms");
        let cap_dir = tmp.path().join("capture");
        write_loopback_terms(&terms_dir, "2026-11-28T00:00:00Z", "permitted");
        let manifest = build_loopback_manifest(srv.port, &[("test.redir", "/redirect-offlist", None)]);
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();

        let res = poll_feed(
            &manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "test.redir".to_owned(),
                url_override: None,
                now_epoch: now,
                jitter_seed: 11,
                slot_override: None,
            },
        )
        .expect("redirect logged");
        assert!(res.request_sent);
        assert_eq!(res.entry.status, Some(302));
        assert_eq!(
            res.entry.location.as_deref(),
            Some("https://offlist.example.invalid/evil")
        );
        assert_eq!(res.entry.outcome, "refused{redirect_offlist}");
        assert!(res.entry.sha256.is_none());
        assert_eq!(srv.hits_for("/redirect-offlist"), 1);
        assert_eq!(srv.total_hits(), 1);
    }

    #[test]
    fn budget_cap() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("budget");
        let terms_dir = tmp.path().join("terms");
        let cap_dir = tmp.path().join("capture");
        write_loopback_terms(&terms_dir, "2026-11-28T00:00:00Z", "permitted");
        let manifest = build_loopback_manifest(srv.port, &[]);
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();

        // Daily cap is 4 for ecollection; requests 1..4 succeed, 5th refuses 345!
        for i in 0..4 {
            let res = poll_feed(
                &manifest,
                &terms_dir,
                &cap_dir,
                &PollOptions {
                    feed_id: "ferc.ecollection.rss".to_owned(),
                    url_override: None,
                    now_epoch: now + i * 60,
                    jitter_seed: 7,
                    slot_override: None,
                },
            )
            .expect("poll within budget");
            assert!(res.request_sent);
            assert_eq!(res.entry.budget_before, 4 - i as u32);
            assert_eq!(res.entry.budget_after, 3 - i as u32);
        }
        assert_eq!(srv.hits_for("/api/rssfeed"), 4);

        let fifth = poll_feed(
            &manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "ferc.ecollection.rss".to_owned(),
                url_override: None,
                now_epoch: now + 300,
                jitter_seed: 7,
                slot_override: None,
            },
        )
        .expect("5th request refused cleanly");
        assert!(!fifth.request_sent);
        assert_eq!(fifth.entry.outcome, "refused{345 HostBudgetExceeded}");
        assert_eq!(fifth.entry.refusal_code, Some(345));
        assert_eq!(fifth.entry.budget_before, 0);
        assert_eq!(fifth.entry.budget_after, 0);
        assert_eq!(srv.hits_for("/api/rssfeed"), 4);
    }

    #[test]
    fn backoff_retry_after() {
        // 503 with Retry-After: 120 must wait >= 120s.
        let wait_ra = compute_backoff_secs(5, 3_600, 1, Some(120), 999, 0);
        assert!(wait_ra >= 120, "expected >= 120s, got {wait_ra}");

        // 6 consecutive failures pause 24h (86400s).
        let wait_6 = compute_backoff_secs(5, 3_600, 6, None, 999, 5);
        assert_eq!(wait_6, 86_400);

        // Also exercise live loopback 503 Retry-After: 120!
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("backoff");
        let terms_dir = tmp.path().join("terms");
        let cap_dir = tmp.path().join("capture");
        write_loopback_terms(&terms_dir, "2026-11-28T00:00:00Z", "permitted");
        let manifest = build_loopback_manifest(srv.port, &[("test.503", "/retry-after-503", None)]);
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();

        let res = poll_feed(
            &manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "test.503".to_owned(),
                url_override: None,
                now_epoch: now,
                jitter_seed: 12345,
                slot_override: None,
            },
        )
        .expect("503 logged");
        assert_eq!(res.entry.status, Some(503));
        assert_eq!(res.entry.retry_after.as_deref(), Some("120"));
        let cd_epoch = parse_rfc3339_utc_secs(res.entry.cooldown_until.as_deref().unwrap()).unwrap();
        assert!(cd_epoch - now >= 120);
        assert_eq!(res.entry.consecutive_failures, 1);

        // Immediate retry before cooldown expires must be skipped without hitting server.
        let skipped = poll_feed(
            &manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "test.503".to_owned(),
                url_override: None,
                now_epoch: now + 30,
                jitter_seed: 12345,
                slot_override: None,
            },
        )
        .expect("cooldown skip");
        assert!(!skipped.request_sent);
        assert_eq!(skipped.entry.outcome, "skipped{cooldown}");
        assert_eq!(srv.hits_for("/retry-after-503"), 1);
    }

    #[test]
    fn terms_expired() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("terms-expired");
        let terms_dir = tmp.path().join("terms");
        let cap_dir = tmp.path().join("capture");
        // 91 days older than 2026-11-29T12:00:00Z -> 2026-08-30T11:00:00Z
        write_loopback_terms(&terms_dir, "2026-08-30T11:00:00Z", "permitted");
        let manifest = build_loopback_manifest(srv.port, &[]);
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();

        let res = poll_feed(
            &manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "ferc.ecollection.rss".to_owned(),
                url_override: None,
                now_epoch: now,
                jitter_seed: 1,
                slot_override: None,
            },
        )
        .expect("expired terms refused");
        assert!(!res.request_sent);
        assert_eq!(res.entry.outcome, "refused{340 TermsUnresolved}");
        assert_eq!(res.entry.refusal_code, Some(340));
        assert_eq!(srv.total_hits(), 0);

        // Unknown and prohibited terms must also refuse 340 with 0 hits.
        for posture in ["unknown", "prohibited"] {
            write_loopback_terms(&terms_dir, "2026-11-28T00:00:00Z", posture);
            let r = poll_feed(
                &manifest,
                &terms_dir,
                &cap_dir,
                &PollOptions {
                    feed_id: "ferc.ecollection.rss".to_owned(),
                    url_override: None,
                    now_epoch: now,
                    jitter_seed: 1,
                    slot_override: None,
                },
            )
            .expect("posture refused");
            assert!(!r.request_sent);
            assert_eq!(r.entry.refusal_code, Some(340));
        }
        assert_eq!(srv.total_hits(), 0);
    }

    #[test]
    fn robots_disallow() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("robots");
        let terms_dir = tmp.path().join("terms");
        let cap_dir = tmp.path().join("capture");
        write_loopback_terms(&terms_dir, "2026-11-28T00:00:00Z", "permitted");
        let manifest =
            build_loopback_manifest(srv.port, &[("test.robots", "/disallowed/secret.csv", None)]);
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();

        let res = poll_feed(
            &manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "test.robots".to_owned(),
                url_override: None,
                now_epoch: now,
                jitter_seed: 2,
                slot_override: None,
            },
        )
        .expect("robots disallowed");
        assert!(!res.request_sent);
        assert_eq!(res.entry.outcome, "refused{341 RobotsDisallowed}");
        assert_eq!(res.entry.refusal_code, Some(341));
        assert_eq!(srv.total_hits(), 0);
    }

    fn load_fixture_manifest_pins() -> BTreeMap<String, (u64, String, String)> {
        let raw = fs::read_to_string(fixtures_dir().join("manifest.toml"))
            .expect("data/fixtures/bd-232/manifest.toml must exist");
        let doc = toml_lite::parse(&raw).expect("valid bd-232 fixture manifest.toml");
        let arr = doc
            .root
            .get("fixture")
            .and_then(toml_lite::Value::as_array)
            .expect("manifest.toml must declare [[fixture]] entries");
        let mut pins = BTreeMap::new();
        for item in arr {
            let tbl = item.as_table().expect("[[fixture]] entry must be table");
            let path = req_str(tbl, "path", "[[fixture]]").expect("fixture.path").to_owned();
            let bytes = u64::try_from(req_i64(tbl, "bytes", "[[fixture]]").expect("fixture.bytes"))
                .expect("non-negative fixture.bytes");
            let sha = req_str(tbl, "sha256", "[[fixture]]").expect("fixture.sha256").to_owned();
            let b3 = req_str(tbl, "blake3", "[[fixture]]").expect("fixture.blake3").to_owned();
            pins.insert(path, (bytes, sha, b3));
        }
        assert!(!pins.is_empty(), "fixture manifest must contain pins");
        pins
    }

    fn rewrite_rechained_log(log_path: &Path, entries: &[CaptureLogEntry]) {
        let mut prev: Option<String> = None;
        let mut out_lines = Vec::with_capacity(entries.len());
        for (idx, src) in entries.iter().enumerate() {
            let mut e = src.clone();
            e.seq = idx as u64;
            e.prev = prev;
            let line = e.to_canonical_json_line();
            prev = Some(sha256::prefixed_digest(line.as_bytes()));
            out_lines.push(line);
        }
        fs::write(log_path, format!("{}\n", out_lines.join("\n"))).expect("write rechained log");
    }

    fn flip_last_hex(digest: &str) -> String {
        let mut s = digest.to_owned();
        let replacement = if s.ends_with('0') { '1' } else { '0' };
        s.pop();
        s.push(replacement);
        s
    }

    #[test]
    fn hash_exact() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("hash-exact");
        let terms_dir = tmp.path().join("terms");
        let cap_dir = tmp.path().join("capture");
        write_loopback_terms(&terms_dir, "2026-11-28T00:00:00Z", "permitted");
        let manifest = build_loopback_manifest(
            srv.port,
            &[
                (
                    "cer.throughput.tcpl-mainline",
                    "/open/energy/throughput-capacity/tcpl-mainline-throughput-and-capacity.csv",
                    None,
                ),
                ("eia.wngsr", "/ngs/wngsr.csv", None),
            ],
        );
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();
        let pins = load_fixture_manifest_pins();

        for (idx, (feed_id, fixture_rel)) in [
            ("ferc.ecollection.rss", "ecollection-rss-2026-11-27-shape.xml"),
            ("cer.throughput.tcpl-mainline", "cer-tcpl-mainline.csv"),
            ("eia.wngsr", "eia-wngsr.csv"),
        ]
        .iter()
        .enumerate()
        {
            let (pinned_bytes, pinned_sha256, pinned_blake3) = pins
                .get(*fixture_rel)
                .unwrap_or_else(|| panic!("missing pin in manifest.toml for {fixture_rel}"));

            let res = poll_feed(
                &manifest,
                &terms_dir,
                &cap_dir,
                &PollOptions {
                    feed_id: (*feed_id).to_owned(),
                    url_override: None,
                    now_epoch: now + (idx as i64) * 60,
                    jitter_seed: 3,
                    slot_override: None,
                },
            )
            .expect("fixture capture");
            assert_eq!(res.entry.outcome, "captured");
            assert_eq!(res.entry.bytes, Some(*pinned_bytes));
            let logged_sha = res.entry.sha256.as_deref().expect("logged sha256");
            assert_eq!(
                logged_sha, pinned_sha256,
                "{feed_id}: captured sha256 must match data/fixtures/bd-232/manifest.toml pin"
            );

            let hex = logged_sha.strip_prefix("sha256:").unwrap();
            let stored_bytes =
                fs::read(cap_dir.join(feed_id).join("objects").join(hex)).unwrap();
            assert_eq!(stored_bytes.len() as u64, *pinned_bytes);
            assert_eq!(sha256::prefixed_digest(&stored_bytes), *pinned_sha256);
            assert_eq!(blake3::prefixed_digest(&stored_bytes), *pinned_blake3);

            let rep = verify_feed_capture(&cap_dir, feed_id, Some(&manifest), false)
                .expect("verify clean");
            assert_eq!(rep.objects_verified, 1);
        }
    }

    #[test]
    fn truncated_gap() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("truncated");
        let terms_dir = tmp.path().join("terms");
        let cap_dir = tmp.path().join("capture");
        write_loopback_terms(&terms_dir, "2026-11-28T00:00:00Z", "permitted");
        let manifest = build_loopback_manifest(srv.port, &[("test.trunc", "/truncated", None)]);
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();

        let res = poll_feed(
            &manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "test.trunc".to_owned(),
                url_override: None,
                now_epoch: now,
                jitter_seed: 4,
                slot_override: None,
            },
        )
        .expect("truncated logged as gap");
        assert_eq!(res.entry.outcome, "gap{incomplete}");
        assert!(res.entry.sha256.is_none());
        let obj_dir = cap_dir.join("test.trunc/objects");
        assert!(!obj_dir.exists() || fs::read_dir(&obj_dir).unwrap().count() == 0);
    }

    #[test]
    fn not_modified() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("not-modified");
        let terms_dir = tmp.path().join("terms");
        let cap_dir = tmp.path().join("capture");
        write_loopback_terms(&terms_dir, "2026-11-28T00:00:00Z", "permitted");
        let manifest = build_loopback_manifest(srv.port, &[]);
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();

        let first = poll_feed(
            &manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "ferc.ecollection.rss".to_owned(),
                url_override: None,
                now_epoch: now,
                jitter_seed: 5,
                slot_override: None,
            },
        )
        .unwrap();
        assert_eq!(first.entry.outcome, "captured");

        let second = poll_feed(
            &manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "ferc.ecollection.rss".to_owned(),
                url_override: None,
                now_epoch: now + 60,
                jitter_seed: 5,
                slot_override: None,
            },
        )
        .unwrap();
        assert_eq!(second.entry.status, Some(304));
        assert_eq!(second.entry.outcome, "not_modified");
        assert!(second.entry.sha256.is_none());
        let obj_count = fs::read_dir(cap_dir.join("ferc.ecollection.rss/objects"))
            .unwrap()
            .count();
        assert_eq!(obj_count, 1);
    }

    #[test]
    fn chain_detects_edit() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("chain-edit");
        let terms_dir = tmp.path().join("terms");
        let cap_dir = tmp.path().join("capture");
        write_loopback_terms(&terms_dir, "2026-11-28T00:00:00Z", "permitted");
        let manifest = build_loopback_manifest(srv.port, &[]);
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();

        for i in 0..3 {
            poll_feed(
                &manifest,
                &terms_dir,
                &cap_dir,
                &PollOptions {
                    feed_id: "ferc.ecollection.rss".to_owned(),
                    url_override: None,
                    now_epoch: now + i * 60,
                    jitter_seed: 6,
                    slot_override: None,
                },
            )
            .unwrap();
        }

        let log_path = cap_dir.join("ferc.ecollection.rss/requests.ndjson");
        let orig = fs::read_to_string(&log_path).unwrap();
        let mut lines: Vec<String> = orig.lines().map(str::to_owned).collect();
        let orig_line0 = lines[0].clone();
        // Flip 1 byte in line 0 (`req-ferc` -> `req-Xerc`).
        lines[0] = lines[0].replacen("req-ferc", "req-Xerc", 1);
        assert_ne!(
            lines[0], orig_line0,
            "tamper test mutation must actually change line 0"
        );
        fs::write(&log_path, format!("{}\n", lines.join("\n"))).unwrap();

        let err = read_and_verify_chain(&log_path).expect_err("tampered chain must fail");
        assert!(
            err.contains("capturelog_chain_broken") && err.contains("seq 1"),
            "chain break must report capturelog_chain_broken at seq 1 (whose prev hashes line 0), got: {err}"
        );
    }

    #[test]
    fn restart_budget() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("restart-budget");
        let terms_dir = tmp.path().join("terms");
        let cap_dir = tmp.path().join("capture");
        write_loopback_terms(&terms_dir, "2026-11-28T00:00:00Z", "permitted");
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();

        // Process 1 spends 2 of 4 daily budget units.
        {
            let m1 = build_loopback_manifest(srv.port, &[]);
            for i in 0..2 {
                let r = poll_feed(
                    &m1,
                    &terms_dir,
                    &cap_dir,
                    &PollOptions {
                        feed_id: "ferc.ecollection.rss".to_owned(),
                        url_override: None,
                        now_epoch: now + i * 60,
                        jitter_seed: 8,
                        slot_override: None,
                    },
                )
                .unwrap();
                assert_eq!(r.entry.budget_after, 3 - i as u32);
            }
        }
        // Fresh Process 2 (reconstructed manifest from scratch) MUST resume at budget_before = 2.
        {
            let m2 = build_loopback_manifest(srv.port, &[]);
            let r3 = poll_feed(
                &m2,
                &terms_dir,
                &cap_dir,
                &PollOptions {
                    feed_id: "ferc.ecollection.rss".to_owned(),
                    url_override: None,
                    now_epoch: now + 600,
                    jitter_seed: 8,
                    slot_override: None,
                },
            )
            .unwrap();
            assert_eq!(r3.entry.budget_before, 2);
            assert_eq!(r3.entry.budget_after, 1);
        }
    }

    // ------------------------------------------------------------------------
    // Negative, Round-6 client-pin, fence/drain/restart, and property tests
    // ------------------------------------------------------------------------

    #[test]
    fn neg_ebb_keyed_and_length_mismatch_refused() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("neg-ebb-keyed");
        let terms_dir = tmp.path().join("terms");
        let cap_dir = tmp.path().join("capture");
        write_loopback_terms(&terms_dir, "2026-11-28T00:00:00Z", "permitted");
        let manifest = build_loopback_manifest(
            srv.port,
            &[("test.workbook", "/length-mismatch", Some(1_108_256))],
        );
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();

        // EBB host refused 340 with 0 hits.
        let ebb = poll_feed(
            &manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "ferc.ecollection.rss".to_owned(),
                url_override: Some("https://tcplus.com/GTN/OAC".to_owned()),
                now_epoch: now,
                jitter_seed: 1,
                slot_override: None,
            },
        )
        .unwrap();
        assert!(!ebb.request_sent);
        assert_eq!(ebb.entry.refusal_code, Some(340));

        // Keyed endpoint refused 342 with 0 hits.
        let keyed = poll_feed(
            &manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "ferc.ecollection.rss".to_owned(),
                url_override: Some("https://api.data.ferc.gov/v1/dataset/34/details".to_owned()),
                now_epoch: now,
                jitter_seed: 1,
                slot_override: None,
            },
        )
        .unwrap();
        assert!(!keyed.request_sent);
        assert_eq!(keyed.entry.refusal_code, Some(342));
        assert_eq!(srv.total_hits(), 0);

        // Length mismatch on expected_bytes logs gap{length_mismatch}, no captured object.
        let mm = poll_feed(
            &manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "test.workbook".to_owned(),
                url_override: None,
                now_epoch: now,
                jitter_seed: 1,
                slot_override: None,
            },
        )
        .unwrap();
        assert_eq!(mm.entry.outcome, "gap{length_mismatch}");
        assert!(mm.entry.sha256.is_none());
    }

    #[test]
    fn neg_client_pin_mismatch_substituted_binary_and_unbound_profile() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("client-neg");
        let terms_dir = tmp.path().join("terms");
        let cap_dir = tmp.path().join("capture");
        write_loopback_terms(&terms_dir, "2026-11-28T00:00:00Z", "permitted");
        let valid_manifest = build_loopback_manifest(srv.port, &[]);
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();

        // Seed 1 valid capture so cursor & budget evidence already exist.
        poll_feed(
            &valid_manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "ferc.ecollection.rss".to_owned(),
                url_override: None,
                now_epoch: now,
                jitter_seed: 9,
                slot_override: None,
            },
        )
        .unwrap();
        let log_path = cap_dir.join("ferc.ecollection.rss/requests.ndjson");
        let before_bytes = fs::read(&log_path).unwrap();
        let hits_before = srv.total_hits();

        let poll_once = |m: &CaptureManifest| {
            poll_feed(
                m,
                &terms_dir,
                &cap_dir,
                &PollOptions {
                    feed_id: "ferc.ecollection.rss".to_owned(),
                    url_override: None,
                    now_epoch: now + 60,
                    jitter_seed: 9,
                    slot_override: None,
                },
            )
        };

        // 1a. SHA-256 pin mismatch at real allow-listed curl path (BLAKE3 stays valid).
        let mut pin_sha_bad = valid_manifest.clone();
        pin_sha_bad.client.executable_sha256 = flip_last_hex(&pin_sha_bad.client.executable_sha256);
        let err_sha = poll_once(&pin_sha_bad).expect_err("sha256 pin mismatch must fail");
        assert!(
            err_sha.contains("client_pin_mismatch (executable_sha256)"),
            "expected executable_sha256 mismatch, got: {err_sha}"
        );
        assert_eq!(srv.total_hits(), hits_before);
        assert_eq!(fs::read(&log_path).unwrap(), before_bytes);

        // 1b. BLAKE3 pin mismatch at real allow-listed curl path (SHA-256 stays valid -> exercises BLAKE3 check!).
        let mut pin_b3_bad = valid_manifest.clone();
        pin_b3_bad.client.executable_blake3 = flip_last_hex(&pin_b3_bad.client.executable_blake3);
        let err_b3 = poll_once(&pin_b3_bad).expect_err("blake3 pin mismatch must fail");
        assert!(
            err_b3.contains("client_pin_mismatch (executable_blake3)"),
            "expected executable_blake3 mismatch, got: {err_b3}"
        );
        assert_eq!(srv.total_hits(), hits_before);
        assert_eq!(fs::read(&log_path).unwrap(), before_bytes);

        // 2a. Same-version substituted binary: rejected by executable_sha256 BEFORE allow-list / --version.
        let sub_path = tmp.path().join("fake-curl.sh");
        let sub_bytes = format!(
            "#!/bin/sh\necho \"{} (substituted)\"\n",
            valid_manifest.client.expected_version
        );
        fs::write(&sub_path, &sub_bytes).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&sub_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&sub_path, perms).unwrap();
        }
        let mut sub_manifest = valid_manifest.clone();
        sub_manifest.client.canonical_path = sub_path.display().to_string();
        let err_sub = poll_once(&sub_manifest)
            .expect_err("same-version substituted binary must be caught by digest pin");
        assert!(
            err_sub.contains("client_pin_mismatch (executable_sha256)")
                && !err_sub.contains("client_path_not_allowlisted"),
            "substituted binary must fail on executable_sha256 before allow-list, got: {err_sub}"
        );
        assert_eq!(srv.total_hits(), hits_before);
        assert_eq!(fs::read(&log_path).unwrap(), before_bytes);

        // 2b. Same-version substituted binary matching SHA-256 must fail on executable_blake3 BEFORE allow-list.
        let mut sub_b3_manifest = sub_manifest.clone();
        sub_b3_manifest.client.executable_sha256 = sha256::prefixed_digest(sub_bytes.as_bytes());
        let err_sub_b3 = poll_once(&sub_b3_manifest)
            .expect_err("substituted binary with mismatched blake3 must fail");
        assert!(
            err_sub_b3.contains("client_pin_mismatch (executable_blake3)")
                && !err_sub_b3.contains("client_path_not_allowlisted"),
            "substituted binary must fail on executable_blake3 before allow-list, got: {err_sub_b3}"
        );

        // 2c. Unallowlisted path with matching SHA-256 AND BLAKE3 must fail specifically on path allow-list.
        let mut sub_unallowed = sub_b3_manifest.clone();
        sub_unallowed.client.executable_blake3 = blake3::prefixed_digest(sub_bytes.as_bytes());
        let err_unallowed = poll_once(&sub_unallowed)
            .expect_err("unallowlisted path must fail even with matching digests");
        assert!(
            err_unallowed.contains("client_path_not_allowlisted"),
            "expected client_path_not_allowlisted, got: {err_unallowed}"
        );

        // 3a. Pure profile_sha256 drift (follow_redirects stays false, all structural checks pass; only connect_timeout_secs changes!).
        let mut pure_drift_manifest = valid_manifest.clone();
        pure_drift_manifest.client.connect_timeout_secs = 6;
        let err_pure_drift = poll_once(&pure_drift_manifest)
            .expect_err("pure profile_sha256 drift must be caught before invocation");
        assert!(
            err_pure_drift.contains("profile_sha256 mismatch"),
            "expected profile_sha256 mismatch, got: {err_pure_drift}"
        );
        assert_eq!(srv.total_hits(), hits_before);
        assert_eq!(fs::read(&log_path).unwrap(), before_bytes);

        // 3b. Structural follow_redirects = true refusal (even with matching recomputed profile_sha256!).
        let mut redir_manifest = valid_manifest.clone();
        redir_manifest.client.follow_redirects = true;
        redir_manifest.client.profile_sha256 = redir_manifest.client.compute_profile_sha256();
        let err_redir = poll_once(&redir_manifest)
            .expect_err("follow_redirects=true must be rejected structurally");
        assert!(
            err_redir.contains("follow_redirects must be false"),
            "expected follow_redirects must be false, got: {err_redir}"
        );
        assert_eq!(srv.total_hits(), hits_before);
        assert_eq!(fs::read(&log_path).unwrap(), before_bytes);

        // 4. Handoff receipt verification: pass VALID manifest (so verify_client_executable PASSES!)
        // and mutate historical log receipts (re-chained cleanly) so lines in the receipt loop fire!
        complete_fence_drain_and_freeze(
            &valid_manifest,
            &cap_dir,
            "ferc.ecollection.rss",
            now + 120,
            9,
            false,
        )
        .unwrap();
        assert!(
            verify_feed_capture(&cap_dir, "ferc.ecollection.rss", Some(&valid_manifest), true)
                .is_ok()
        );

        let (clean_entries, _) = read_and_verify_chain(&log_path).unwrap();

        // 4a. Historical receipt client.executable_sha256 mismatch.
        let mut sha_entries = clean_entries.clone();
        sha_entries[0].client_executable_sha256 =
            flip_last_hex(&sha_entries[0].client_executable_sha256);
        rewrite_rechained_log(&log_path, &sha_entries);
        let err_h_sha =
            verify_feed_capture(&cap_dir, "ferc.ecollection.rss", Some(&valid_manifest), true)
                .expect_err("historical receipt sha256 mismatch must fail handoff verify");
        assert!(
            err_h_sha.contains("handoff_client_pin_mismatch (executable_sha256)")
                && err_h_sha.contains("seq 0"),
            "expected handoff_client_pin_mismatch (executable_sha256) at seq 0, got: {err_h_sha}"
        );

        // 4b. Historical receipt client.executable_blake3 mismatch.
        let mut b3_entries = clean_entries.clone();
        b3_entries[0].client_executable_blake3 =
            flip_last_hex(&b3_entries[0].client_executable_blake3);
        rewrite_rechained_log(&log_path, &b3_entries);
        let err_h_b3 =
            verify_feed_capture(&cap_dir, "ferc.ecollection.rss", Some(&valid_manifest), true)
                .expect_err("historical receipt blake3 mismatch must fail handoff verify");
        assert!(
            err_h_b3.contains("handoff_client_pin_mismatch (executable_blake3)")
                && err_h_b3.contains("seq 0"),
            "expected handoff_client_pin_mismatch (executable_blake3) at seq 0, got: {err_h_b3}"
        );

        // 4c. Historical receipt client.profile_sha256 drift.
        let mut prof_entries = clean_entries;
        prof_entries[0].client_profile_sha256 =
            flip_last_hex(&prof_entries[0].client_profile_sha256);
        rewrite_rechained_log(&log_path, &prof_entries);
        let err_h_prof =
            verify_feed_capture(&cap_dir, "ferc.ecollection.rss", Some(&valid_manifest), true)
                .expect_err("historical receipt profile drift must fail handoff verify");
        assert!(
            err_h_prof.contains("handoff_client_profile_drift") && err_h_prof.contains("seq 0"),
            "expected handoff_client_profile_drift at seq 0, got: {err_h_prof}"
        );
    }

    #[test]
    fn neg_curl_exec_observation_rejects_dropped_no_location_and_unspawned_client() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("curl-exec-obs");
        let terms_dir = tmp.path().join("terms");
        let cap_dir = tmp.path().join("capture");
        write_loopback_terms(&terms_dir, "2026-11-28T00:00:00Z", "permitted");
        let manifest = build_loopback_manifest(srv.port, &[]);
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();

        let res = poll_feed(
            &manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "ferc.ecollection.rss".to_owned(),
                url_override: None,
                now_epoch: now,
                jitter_seed: 44,
                slot_override: None,
            },
        )
        .expect("rss capture");
        let exec = res
            .entry
            .client_exec
            .as_ref()
            .expect("live capture must record observed curl execution");
        assert_eq!(exec.bin, "curl");
        assert_eq!(exec.bin_digest, manifest.client.executable_blake3);
        assert_eq!(exec.exit, Some(0));
        assert_eq!(exec.signal, None);
        assert!(exec.argv.iter().any(|a| a == "--no-location"));
        assert!(
            exec.argv
                .windows(2)
                .any(|w| w[0] == "-H" && w[1] == "Accept-Encoding: identity")
        );
        validate_observed_curl_exec(&res.entry, &manifest.client, None)
            .expect("real observed exec passes validation");

        let log_path = cap_dir.join("ferc.ecollection.rss/requests.ndjson");
        let (clean_entries, _) = read_and_verify_chain(&log_path).unwrap();

        // 1. Build that drops `--no-location` fails both helper and verify_feed_capture.
        let mut no_noloc = clean_entries.clone();
        no_noloc[0]
            .client_exec
            .as_mut()
            .unwrap()
            .argv
            .retain(|a| a != "--no-location");
        rewrite_rechained_log(&log_path, &no_noloc);
        let err_noloc =
            verify_feed_capture(&cap_dir, "ferc.ecollection.rss", Some(&manifest), false)
                .expect_err("dropping --no-location must fail verify");
        assert!(
            err_noloc.contains("client_exec_missing_no_location"),
            "expected client_exec_missing_no_location, got: {err_noloc}"
        );

        // 2. Build that passes `--location` fails immediately.
        let mut with_loc = clean_entries.clone();
        for a in &mut with_loc[0].client_exec.as_mut().unwrap().argv {
            if a == "--no-location" {
                *a = "--location".to_owned();
            }
        }
        rewrite_rechained_log(&log_path, &with_loc);
        let err_loc =
            verify_feed_capture(&cap_dir, "ferc.ecollection.rss", Some(&manifest), false)
                .expect_err("passing --location must fail verify");
        assert!(
            err_loc.contains("client_exec_forbidden_location_flag"),
            "expected client_exec_forbidden_location_flag, got: {err_loc}"
        );

        // 3. Build that drops `Accept-Encoding: identity` fails immediately.
        let mut no_ae = clean_entries.clone();
        no_ae[0]
            .client_exec
            .as_mut()
            .unwrap()
            .argv
            .retain(|a| a != "Accept-Encoding: identity");
        rewrite_rechained_log(&log_path, &no_ae);
        let err_ae = verify_feed_capture(&cap_dir, "ferc.ecollection.rss", Some(&manifest), false)
            .expect_err("dropping Accept-Encoding: identity must fail verify");
        assert!(
            err_ae.contains("client_exec_missing_accept_encoding"),
            "expected client_exec_missing_accept_encoding, got: {err_ae}"
        );

        // 4. Unspawned client (e.g. raw TcpStream with client_exec = None) fails immediately.
        let mut no_exec = clean_entries;
        no_exec[0].client_exec = None;
        rewrite_rechained_log(&log_path, &no_exec);
        let err_missing =
            verify_feed_capture(&cap_dir, "ferc.ecollection.rss", Some(&manifest), false)
                .expect_err("missing client_exec must fail verify");
        assert!(
            err_missing.contains("client_exec_missing"),
            "expected client_exec_missing, got: {err_missing}"
        );
    }

    #[test]
    fn neg_handoff_rejects_bad_order_post_fence_activity_and_corrupt_cursor() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("handoff-neg");
        let terms_dir = tmp.path().join("terms");
        let cap_dir = tmp.path().join("capture");
        write_loopback_terms(&terms_dir, "2026-11-28T00:00:00Z", "permitted");
        let manifest = build_loopback_manifest(srv.port, &[]);
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();

        poll_feed(
            &manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "ferc.ecollection.rss".to_owned(),
                url_override: None,
                now_epoch: now,
                jitter_seed: 55,
                slot_override: None,
            },
        )
        .unwrap();
        complete_fence_drain_and_freeze(
            &manifest,
            &cap_dir,
            "ferc.ecollection.rss",
            now + 60,
            55,
            false,
        )
        .unwrap();
        assert!(
            verify_feed_capture(&cap_dir, "ferc.ecollection.rss", Some(&manifest), true).is_ok()
        );

        let log_path = cap_dir.join("ferc.ecollection.rss/requests.ndjson");
        let (clean_entries, _) = read_and_verify_chain(&log_path).unwrap();
        let cursor_idx = clean_entries
            .iter()
            .position(|e| e.event == "cursor")
            .expect("cursor entry");
        let fenced_idx = clean_entries
            .iter()
            .position(|e| e.event == "fenced")
            .expect("fenced entry");
        assert_eq!(cursor_idx + 1, fenced_idx);

        // 1. fenced emitted before cursor -> handoff_cursor_after_fence.
        let mut swapped = clean_entries.clone();
        swapped.swap(cursor_idx, fenced_idx);
        rewrite_rechained_log(&log_path, &swapped);
        let err_order =
            verify_feed_capture(&cap_dir, "ferc.ecollection.rss", Some(&manifest), true)
                .expect_err("fenced before cursor must fail handoff verify");
        assert!(
            err_order.contains("handoff_cursor_after_fence"),
            "expected handoff_cursor_after_fence, got: {err_order}"
        );

        // 2. Live captured request appended after fenced -> handoff_activity_after_fence.
        let mut post_cap = clean_entries.clone();
        let mut extra_cap = clean_entries[0].clone();
        extra_cap.request_id = "req-ferc.ecollection.rss-postfence".to_owned();
        extra_cap.started_at = format_rfc3339_utc_secs(now + 120);
        extra_cap.ended_at = format_rfc3339_utc_secs(now + 120);
        post_cap.push(extra_cap);
        rewrite_rechained_log(&log_path, &post_cap);
        let err_post =
            verify_feed_capture(&cap_dir, "ferc.ecollection.rss", Some(&manifest), true)
                .expect_err("captured request after fenced must fail handoff verify");
        assert!(
            err_post.contains("handoff_activity_after_fence"),
            "expected handoff_activity_after_fence, got: {err_post}"
        );

        // 3. Cursor omitting last_object_sha256 (None) -> handoff_cursor_object_mismatch.
        let mut no_obj = clean_entries.clone();
        no_obj[cursor_idx].last_object_sha256 = None;
        no_obj[fenced_idx].last_object_sha256 = None;
        rewrite_rechained_log(&log_path, &no_obj);
        let err_obj =
            verify_feed_capture(&cap_dir, "ferc.ecollection.rss", Some(&manifest), true)
                .expect_err("cursor missing last_object_sha256 must fail handoff verify");
        assert!(
            err_obj.contains("handoff_cursor_object_mismatch"),
            "expected handoff_cursor_object_mismatch, got: {err_obj}"
        );

        // 4. Cursor with corrupted budget_after = 999 -> handoff_cursor_budget_mismatch.
        let mut bad_budget = clean_entries;
        bad_budget[cursor_idx].budget_before = 999;
        bad_budget[cursor_idx].budget_after = 999;
        bad_budget[fenced_idx].budget_before = 999;
        bad_budget[fenced_idx].budget_after = 999;
        rewrite_rechained_log(&log_path, &bad_budget);
        let err_budget =
            verify_feed_capture(&cap_dir, "ferc.ecollection.rss", Some(&manifest), true)
                .expect_err("cursor budget_after=999 must fail handoff verify");
        assert!(
            err_budget.contains("handoff_cursor_budget_mismatch"),
            "expected handoff_cursor_budget_mismatch, got: {err_budget}"
        );
    }

    #[test]
    fn fence_drain_restart_and_freeze() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("fence-restart");
        let terms_dir = tmp.path().join("terms");
        let cap_dir = tmp.path().join("capture");
        write_loopback_terms(&terms_dir, "2026-11-28T00:00:00Z", "permitted");
        let manifest = build_loopback_manifest(srv.port, &[]);
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();

        // 1 initial capture -> budget_after = 3.
        let r1 = poll_feed(
            &manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "ferc.ecollection.rss".to_owned(),
                url_override: None,
                now_epoch: now,
                jitter_seed: 77,
                slot_override: None,
            },
        )
        .unwrap();
        assert_eq!(r1.entry.budget_after, 3);
        let hits_before_fence = srv.total_hits();

        // Open fence (step 1 only) — simulates crash/restart during in-flight drain.
        request_fence(&manifest, &cap_dir, "ferc.ecollection.rss", now + 10, 77).unwrap();

        // Restarted tool tries to poll: MUST detect open fence, complete drain+freeze+fenced, send 0 requests!
        let restarted = poll_feed(
            &manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "ferc.ecollection.rss".to_owned(),
                url_override: None,
                now_epoch: now + 20,
                jitter_seed: 77,
                slot_override: None,
            },
        )
        .unwrap();
        assert!(!restarted.request_sent);
        assert_eq!(restarted.entry.event, "fenced");
        assert_eq!(restarted.entry.budget_after, 3);
        assert_eq!(srv.total_hits(), hits_before_fence);

        // Subsequent poll after fenced logs refused{fenced} and sends 0 requests.
        let after = poll_feed(
            &manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "ferc.ecollection.rss".to_owned(),
                url_override: None,
                now_epoch: now + 30,
                jitter_seed: 77,
                slot_override: None,
            },
        )
        .unwrap();
        assert!(!after.request_sent);
        assert_eq!(after.entry.outcome, "refused{fenced}");
        assert_eq!(srv.total_hits(), hits_before_fence);

        // Handoff verify succeeds and exposes frozen cursor with residual budget = 3.
        let rep = verify_feed_capture(&cap_dir, "ferc.ecollection.rss", Some(&manifest), true)
            .expect("fenced feed passes handoff verification");
        assert!(rep.fenced);
        let cursor = rep.final_cursor.expect("frozen cursor present");
        assert_eq!(cursor.budget_after, 3);
        assert_eq!(cursor.last_object_sha256, r1.entry.sha256);
    }

    #[test]
    fn corrupted_object_detected_by_verify() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("corrupt-obj");
        let terms_dir = tmp.path().join("terms");
        let cap_dir = tmp.path().join("capture");
        write_loopback_terms(&terms_dir, "2026-11-28T00:00:00Z", "permitted");
        let manifest = build_loopback_manifest(srv.port, &[]);
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();

        let res = poll_feed(
            &manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "ferc.ecollection.rss".to_owned(),
                url_override: None,
                now_epoch: now,
                jitter_seed: 10,
                slot_override: None,
            },
        )
        .unwrap();
        let hex = res.entry.sha256.as_deref().unwrap().strip_prefix("sha256:").unwrap();
        let obj_path = cap_dir.join("ferc.ecollection.rss/objects").join(hex);
        let mut bytes = fs::read(&obj_path).unwrap();
        bytes[0] ^= 0xFF;
        fs::write(&obj_path, &bytes).unwrap();

        let err = verify_feed_capture(&cap_dir, "ferc.ecollection.rss", Some(&manifest), false)
            .expect_err("corrupted object must fail verification");
        assert!(err.contains("capture_object_corrupt"));
    }

    #[test]
    fn prop_content_addressed_append_only_and_no_endpoint_expansion() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("prop-invariants");
        let terms_dir = tmp.path().join("terms");
        let cap_dir = tmp.path().join("capture");
        write_loopback_terms(&terms_dir, "2026-11-28T00:00:00Z", "permitted");
        let mut manifest =
            build_loopback_manifest(srv.port, &[("test.redir", "/redirect-offlist", None)]);
        // Disable conditional_get on rss feed so two consecutive 200 captures receive identical bytes.
        manifest.feeds.get_mut("ferc.ecollection.rss").unwrap().conditional_get = false;
        let orig_urls: BTreeSet<String> = manifest.feeds.values().map(|f| f.url.clone()).collect();
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();

        let log_path = cap_dir.join("ferc.ecollection.rss/requests.ndjson");
        let r1 = poll_feed(
            &manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "ferc.ecollection.rss".to_owned(),
                url_override: None,
                now_epoch: now,
                jitter_seed: 21,
                slot_override: None,
            },
        )
        .unwrap();
        let bytes_after_1 = fs::read(&log_path).unwrap();

        let r2 = poll_feed(
            &manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "ferc.ecollection.rss".to_owned(),
                url_override: None,
                now_epoch: now + 60,
                jitter_seed: 21,
                slot_override: None,
            },
        )
        .unwrap();
        let bytes_after_2 = fs::read(&log_path).unwrap();

        // Append-only: earlier bytes are a strict prefix of later bytes.
        assert!(bytes_after_2.starts_with(&bytes_after_1));
        assert!(bytes_after_2.len() > bytes_after_1.len());
        // Content-addressed: identical bytes produce 1 object file, 2 log entries.
        assert_eq!(r1.entry.sha256, r2.entry.sha256);
        let obj_count = fs::read_dir(cap_dir.join("ferc.ecollection.rss/objects"))
            .unwrap()
            .count();
        assert_eq!(obj_count, 1);

        // Redirect response never expands manifest endpoint set.
        let _ = poll_feed(
            &manifest,
            &terms_dir,
            &cap_dir,
            &PollOptions {
                feed_id: "test.redir".to_owned(),
                url_override: None,
                now_epoch: now + 120,
                jitter_seed: 21,
                slot_override: None,
            },
        )
        .unwrap();
        let after_urls: BTreeSet<String> = manifest.feeds.values().map(|f| f.url.clone()).collect();
        assert_eq!(orig_urls, after_urls);
    }

    #[test]
    fn pinned_curl_ignores_ambient_config_and_proxy() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("ambient-curl");
        let manifest = build_loopback_manifest(srv.port, &[]);
        fs::write(tmp.path().join(".curlrc"), format!(
            "url = \"http://127.0.0.1:{}/off-list-from-config\"\nretry = 3\n", srv.port
        )).unwrap();
        let headers = tmp.path().join("headers");
        let body = tmp.path().join("body");
        let mut command = pinned_request_command(
            &manifest.client, &manifest.feeds["ferc.ecollection.rss"].url,
            None, None, None, &headers, &body,
        ).unwrap();
        // Change only the child environment; parallel tests retain their environment.
        command.env("CURL_HOME", tmp.path()).env("XDG_CONFIG_HOME", tmp.path())
            .env("http_proxy", format!("http://127.0.0.1:{}", srv.port))
            .env("all_proxy", format!("http://127.0.0.1:{}", srv.port))
            .env("NO_PROXY", "").env("no_proxy", "");
        let result = command.output().unwrap();
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        assert_eq!(srv.hits_for("/api/rssfeed"), 1);
        assert_eq!(srv.total_hits(), 1, "ambient settings must not add URLs or proxy requests");
        assert_eq!(fs::read(body).unwrap(), fs::read(fixtures_dir().join("ecollection-rss-2026-11-27-shape.xml")).unwrap());
    }

    #[test]
    fn final_response_headers_do_not_inherit_interim_metadata() {
        let (status, headers) = parse_http_headers(
            b"HTTP/1.1 103 Early Hints\r\nETag: stale\r\nContent-Length: 999\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 7\r\n\r\n"
        );
        assert_eq!(status, Some(200));
        assert_eq!(headers.get("content-length").map(String::as_str), Some("7"));
        assert!(!headers.contains_key("etag"));
        assert!(!version_matches("curl 8.7.10 build", "curl 8.7.1"));
        assert!(version_matches("curl 8.7.1 build", "curl 8.7.1"));
    }

    #[test]
    fn host_rate_is_shared_replayed_and_not_reset_at_midnight() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("shared-rate");
        let terms = tmp.path().join("terms");
        let cap = tmp.path().join("capture");
        write_loopback_terms(&terms, "2026-11-28T00:00:00Z", "permitted");
        let mut manifest = build_loopback_manifest(srv.port, &[("eia.wngsr", "/ngs/wngsr.csv", None)]);
        manifest.host_budgets.get_mut("127.0.0.1").unwrap().window_cap = 8;
        let now = parse_rfc3339_utc_secs("2026-11-29T23:59:59Z").unwrap();
        for feed in ["ferc.ecollection.rss", "eia.wngsr"] {
            let result = poll_feed(&manifest, &terms, &cap, &PollOptions {
                feed_id: feed.to_owned(), url_override: None, now_epoch: now,
                jitter_seed: 232, slot_override: None,
            }).unwrap();
            assert!(result.request_sent);
        }
        let hits = srv.total_hits();
        let restarted_manifest = manifest.clone();
        for elapsed in [0, 1] {
            let denied = poll_feed(&restarted_manifest, &terms, &cap, &PollOptions {
                feed_id: "ferc.ecollection.rss".to_owned(), url_override: None,
                now_epoch: now + elapsed, jitter_seed: 232, slot_override: None,
            }).unwrap();
            assert!(!denied.request_sent);
            assert_eq!(denied.entry.refusal_code, Some(345));
            assert_eq!(denied.entry.budget_before, denied.entry.budget_after);
        }
        assert_eq!(srv.total_hits(), hits);
        let admitted = poll_feed(&restarted_manifest, &terms, &cap, &PollOptions {
            feed_id: "ferc.ecollection.rss".to_owned(), url_override: None,
            now_epoch: now + 2, jitter_seed: 232, slot_override: None,
        }).unwrap();
        assert!(admitted.request_sent, "500 mHz replenishes one token in two seconds");
        assert_eq!(admitted.entry.budget_before, 8, "daily cap resets independently of burst credit");
        assert_eq!(srv.total_hits(), hits + 1);
        let err = poll_feed(&manifest, &terms, &cap, &PollOptions {
            feed_id: "eia.wngsr".to_owned(), url_override: None,
            now_epoch: now, jitter_seed: 232, slot_override: None,
        }).unwrap_err();
        assert!(err.contains("capture_clock_regression"));
        assert_eq!(srv.total_hits(), hits + 1);
    }

    #[test]
    fn receipts_reject_schema_coercion_and_forged_handoff_state() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("receipt-semantics");
        let terms = tmp.path().join("terms");
        let cap = tmp.path().join("capture");
        write_loopback_terms(&terms, "2026-11-28T00:00:00Z", "permitted");
        let manifest = build_loopback_manifest(srv.port, &[]);
        let feed = "ferc.ecollection.rss";
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();
        let invalid_slot = poll_feed(&manifest, &terms, &cap, &PollOptions {
            feed_id: feed.to_owned(), url_override: None, now_epoch: now,
            jitter_seed: 232, slot_override: Some("not-a-timestamp".to_owned()),
        }).unwrap_err();
        assert!(invalid_slot.contains("capture_invalid_slot"));
        assert_eq!(srv.total_hits(), 0);
        assert!(!feed_log_path(&cap, feed).unwrap().exists(), "invalid slot must not strand the receipt log");

        for offset in [0, 60] {
            poll_feed(&manifest, &terms, &cap, &PollOptions {
                feed_id: feed.to_owned(), url_override: None, now_epoch: now + offset,
                jitter_seed: 232, slot_override: None,
            }).unwrap();
        }
        complete_fence_drain_and_freeze(&manifest, &cap, feed, now + 120, 232, false).unwrap();
        let (entries, _) = read_and_verify_chain(&feed_log_path(&cap, feed).unwrap()).unwrap();
        let (_, cursor) = validate_capture_receipts(&entries, feed, Some(&manifest), true).unwrap();
        assert_eq!(cursor.unwrap().slot.as_deref(), Some("2026-11-29T12:01:00Z"), "304 must advance the scheduled slot");
        let json = entries[0].to_canonical_json_line();
        for (from, to) in [
            ("\"budget_after\":3", "\"budget_after\":4294967299"),
            ("\"status\":200", "\"status\":65736"),
            ("\"refusal_code\":null", "\"refusal_code\":\"345\""),
            ("\"prev\":null", "\"prev\":false"),
            ("\"signal\":null", "\"signal\":\"9\""),
            ("\"exit\":0", "\"exit\":4294967296"),
        ] {
            assert!(json.contains(from));
            assert!(CaptureLogEntry::from_json_line(&json.replace(from, to)).is_err(), "accepted malformed field: {to}");
        }
        type ReceiptMutation = fn(&mut Vec<CaptureLogEntry>);
        let mutations: &[(&str, ReceiptMutation)] = &[
            ("foreign feed", |es| es[0].feed = "another.feed".to_owned()),
            ("foreign host", |es| es[0].host = "offlist.invalid".to_owned()),
            ("foreign URL", |es| es[0].url.push_str("?not-allowed")),
            ("manifest digest", |es| es[0].manifest_sha256 = sha256::prefixed_digest(b"other manifest")),
            ("client path", |es| es[0].client_path.push_str(".other")),
            ("profile ID", |es| es[0].client_profile_id.push_str("-other")),
            ("user agent", |es| es[0].client_user_agent.push_str(" other")),
            ("client version", |es| es[0].client_version = "curl 0.0.0".to_owned()),
            ("extra client URL", |es| {
                let exec = es[0].client_exec.as_mut().unwrap();
                exec.argv.splice(1..1, ["--url".to_owned(), "https://offlist.invalid/".to_owned()]);
            }),
            ("late client override", |es| {
                let exec = es[0].client_exec.as_mut().unwrap();
                exec.argv.splice(1..1, ["--retry".to_owned(), "3".to_owned()]);
            }),
            ("missing config isolation", |es| {
                es[0].client_exec.as_mut().unwrap().argv.remove(0);
            }),
            ("charged capture", |es| es[0].budget_after = es[0].budget_before),
            ("missing bytes", |es| es[0].bytes = None),
            ("wrong response", |es| es[0].status = Some(304)),
            ("malformed object", |es| es[0].sha256 = Some("sha256:../outside".to_owned())),
            ("unknown event", |es| es[2].event = "invented".to_owned()),
            ("cursor retries", |es| {
                for e in &mut es[3..=4] { e.consecutive_failures = 3; }
            }),
            ("fence mismatch", |es| es[4].budget_after = 1),
            ("missing drain", |es| { es.remove(2); }),
            ("missing cursor", |es| { es.remove(3); }),
            ("post-fence capture", |es| {
                let mut appended = es[0].clone();
                appended.seq = es.len() as u64;
                appended.request_id = format!("req-{}-{:06}", appended.feed, appended.seq);
                es.push(appended);
            }),
        ];
        for (label, mutate) in mutations {
            let mut invalid = entries.clone();
            mutate(&mut invalid);
            assert!(validate_capture_receipts(&invalid, feed, Some(&manifest), true).is_err(), "accepted {label}");
        }
        let mut wrong_slot = entries.clone();
        for e in &mut wrong_slot[3..=4] {
            e.slot = Some("2026-11-29T12:00:00Z".to_owned());
        }
        assert_eq!(
            validate_capture_receipts(&wrong_slot, feed, Some(&manifest), true).unwrap_err(),
            "capture_receipt_invalid at seq 3: lifecycle receipt slot differs from replayed feed state"
        );
        let mut wrong_retry = entries.clone();
        for e in &mut wrong_retry[3..=4] {
            e.retry_after_until = Some("2026-11-29T14:00:00Z".to_owned());
        }
        assert_eq!(
            validate_capture_receipts(&wrong_retry, feed, Some(&manifest), true).unwrap_err(),
            "capture_receipt_invalid at seq 3: lifecycle receipt retry deadline differs from replayed feed state"
        );
        assert!(validate_capture_receipts(&entries[..4], feed, Some(&manifest), true).is_err());
        assert!(validate_capture_receipts(&[], "not-a-feed", Some(&manifest), false).is_err());
    }

    #[test]
    fn production_fence_refuses_timeout_simulation_before_creating_state() {
        let tmp = TempTestDir::new("production-fence");
        let cap = tmp.path().join("capture");
        let manifest = repo_root().join("xtask/capture/feeds.toml");
        let mut args = [
            "ferc.ecollection.rss", "--manifest", manifest.to_str().unwrap(),
            "--capture-dir", cap.to_str().unwrap(), "--simulate-inflight-timeout",
        ].map(str::to_owned).to_vec();
        assert_eq!(cmd_fence(&args), ExitCode::from(2));
        assert!(!cap.exists());
        args.push("--request-only".to_owned());
        assert_eq!(cmd_fence(&args), ExitCode::from(2));
        assert!(!cap.exists());
    }

    #[test]
    fn restart_after_frozen_cursor_preserves_snapshot_and_is_idempotent() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("cursor-restart");
        let terms = tmp.path().join("terms");
        let cap = tmp.path().join("capture");
        write_loopback_terms(&terms, "2026-11-28T00:00:00Z", "permitted");
        let manifest = build_loopback_manifest(srv.port, &[]);
        let feed = "ferc.ecollection.rss";
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();
        poll_feed(&manifest, &terms, &cap, &PollOptions {
            feed_id: feed.to_owned(), url_override: None, now_epoch: now,
            jitter_seed: 232, slot_override: None,
        }).unwrap();
        complete_fence_drain_and_freeze(&manifest, &cap, feed, now + 60, 232, true).unwrap();
        let (entries, _) = read_and_verify_chain(&feed_log_path(&cap, feed).unwrap()).unwrap();
        assert!(entries.iter().any(|e| e.event == "gap" && e.outcome == "gap{in_flight_timeout}"));
        let frozen = &entries[entries.len() - 2];
        assert_eq!(frozen.event, "cursor");
        // A separate crash snapshot ends precisely after the durable cursor write.
        let crash_cap = tmp.path().join("crash-capture");
        for entry in &entries[..entries.len() - 1] {
            append_log_entry(&feed_log_path(&crash_cap, feed).unwrap(), entry).unwrap();
        }
        let before = fs::read(feed_log_path(&crash_cap, feed).unwrap()).unwrap();
        let fenced = complete_fence_drain_and_freeze(&manifest, &crash_cap, feed, now + 86_400, 232, true).unwrap();
        assert_eq!(fenced.budget_after, frozen.budget_after, "preserve the frozen window's budget");
        let after = fs::read(feed_log_path(&crash_cap, feed).unwrap()).unwrap();
        assert!(after.starts_with(&before));
        let (replayed, _) = read_and_verify_chain(&feed_log_path(&crash_cap, feed).unwrap()).unwrap();
        assert_eq!(replayed.len(), entries.len());
        assert!(validate_capture_receipts(&replayed, feed, Some(&manifest), true).is_ok());
        assert_eq!(complete_fence_drain_and_freeze(&manifest, &crash_cap, feed, now + 86_401, 232, true).unwrap(), fenced);
        assert_eq!(fs::read(feed_log_path(&crash_cap, feed).unwrap()).unwrap(), after);
        assert!(record_missed_slot(&manifest, &crash_cap, feed, "2026-11-30T12:00:00Z", now + 86_400, 232).is_err());
        assert_eq!(srv.total_hits(), 1);
    }

    #[test]
    fn prop_jitter_replay_deterministic() {
        for seed in [1u64, 42, 232_0001, u64::MAX - 7] {
            for seq in 0u64..16 {
                for failures in 1u32..=7 {
                    let a = compute_backoff_secs(5, 3_600, failures, Some(30), seed, seq);
                    let b = compute_backoff_secs(5, 3_600, failures, Some(30), seed, seq);
                    assert_eq!(a, b);
                    assert!(a >= 30);
                    if failures >= 6 {
                        assert_eq!(a, 86_400);
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------------------
    // Owner decisions of 2026-12-26: one pinned redirect hop, and pinned POSTs
    // ------------------------------------------------------------------------

    fn loopback_feed(port: u16, id: &str, route: &str) -> FeedSpec {
        FeedSpec {
            id: id.to_owned(),
            host: "127.0.0.1".to_owned(),
            url: format!("http://127.0.0.1:{port}{route}"),
            cadence: "daily".to_owned(),
            conditional_get: true,
            expected_bytes: None,
            max_retries: 3,
            post_body: None,
            redirect_hop: None,
        }
    }

    fn poll_once(manifest: &CaptureManifest, terms_dir: &Path, cap_dir: &Path, feed: &str, now: i64) -> PollResult {
        poll_feed(manifest, terms_dir, cap_dir, &PollOptions {
            feed_id: feed.to_owned(),
            url_override: None,
            now_epoch: now,
            jitter_seed: 232,
            slot_override: None,
        })
        .expect("poll logs cleanly")
    }

    fn feed_entries(cap_dir: &Path, feed: &str) -> Vec<CaptureLogEntry> {
        read_and_verify_chain(&cap_dir.join(feed).join("requests.ndjson")).expect("chain verifies").0
    }

    fn hop_manifest(port: u16, id: &str, route: &str, hop_path: Option<&str>) -> CaptureManifest {
        let mut manifest = build_loopback_manifest(port, &[]);
        let mut feed = loopback_feed(port, id, route);
        feed.redirect_hop = hop_path.map(|path| format!("http://127.0.0.1:{port}{path}"));
        manifest.feeds.insert(id.to_owned(), feed);
        manifest
    }

    #[test]
    fn redirect_hop_target_rules() {
        let base = "https://ir.eia.gov/secure/ngs/wngsr.csv";
        assert!(is_allowed_redirect_hop(
            base,
            "https://ir.eia.gov/secure/ngs/wngsr.csv?Policy=eyJTdGF0~ZW1lbnQ_&Signature=a-b~c_d&Key-Pair-Id=K2JCJMDEHXQW5F"
        ));
        let too_long = format!("{base}?{}", "a".repeat(MAX_REDIRECT_HOP_URL_BYTES));
        for bad in [
            "https://ir.eia.gov/secure/ngs/wngsr.csv",
            "https://ir.eia.gov/secure/ngs/wngsr.csv?",
            "https://ir.eia.gov/secure/ngs/wngsr.csv2?x=1",
            "https://ir.eia.gov/secure/ngs/wngsr.csv/../other.csv?x=1",
            "https://ir.eia.gov:8443/secure/ngs/wngsr.csv?x=1",
            "https://evil.example/secure/ngs/wngsr.csv?x=1",
            "http://ir.eia.gov/secure/ngs/wngsr.csv?x=1",
            "https://ir.eia.gov/secure/ngs/wngsr.csv?x=1#frag",
            "https://ir.eia.gov/secure/ngs/wngsr.csv?x=1 y",
            "https://ir.eia.gov/secure/ngs/wngsr.csv?api_key=abc",
            "https://ir.eia.gov/secure/ngs/wngsr.csv?token=abc",
            too_long.as_str(),
        ] {
            assert!(!is_allowed_redirect_hop(base, bad), "admitted `{bad}`");
        }
    }

    #[test]
    fn redirect_hop_follows_the_one_declared_target() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("hop");
        let terms_dir = tmp.path().join("terms");
        let cap_dir = tmp.path().join("capture");
        write_loopback_terms(&terms_dir, "2026-11-28T00:00:00Z", "permitted");
        let manifest = hop_manifest(srv.port, "test.hop", "/ngs/hop-source.csv", Some("/secure/ngs/wngsr.csv"));
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();
        let target = format!("http://127.0.0.1:{}{FIXTURE_HOP_TARGET}", srv.port);
        let eia = fs::read(fixtures_dir().join("eia-wngsr.csv")).unwrap();

        let res = poll_once(&manifest, &terms_dir, &cap_dir, "test.hop", now);
        assert!(res.request_sent);
        assert_eq!((res.entry.seq, res.entry.outcome.as_str(), res.entry.url.as_str()), (1, "captured", target.as_str()));
        assert_eq!(res.entry.sha256.as_deref(), Some(sha256::prefixed_digest(&eia).as_str()));
        assert_eq!((srv.hits_for("/ngs/hop-source.csv"), srv.hits_for(FIXTURE_HOP_TARGET), srv.total_hits()), (1, 1, 2));
        let entries = feed_entries(&cap_dir, "test.hop");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].outcome, OUTCOME_REDIRECT_HOP);
        assert_eq!(entries[0].status, Some(302));
        assert_eq!(entries[0].location.as_deref(), Some(target.as_str()));
        // Each request is charged once: 4 -> 3 -> 2 on the day's cap of 4.
        let budgets: Vec<(u32, u32)> = entries.iter().map(|e| (e.budget_before, e.budget_after)).collect();
        assert_eq!(budgets, [(4, 3), (3, 2)]);
        verify_feed_capture(&cap_dir, "test.hop", Some(&manifest), false).expect("hop log verifies");

        // A minute later the source request carries no validators; the hop sends the ETag it captured and gets 304.
        let res = poll_once(&manifest, &terms_dir, &cap_dir, "test.hop", now + 60);
        assert_eq!(res.entry.outcome, "not_modified");
        let entries = feed_entries(&cap_dir, "test.hop");
        assert_eq!(entries.len(), 4);
        let argv = |e: &CaptureLogEntry| e.client_exec.clone().expect("dispatched").argv;
        assert!(!argv(&entries[2]).iter().any(|a| a.starts_with("If-None-Match")));
        assert!(argv(&entries[3]).iter().any(|a| a == "If-None-Match: \"eia-hop-v1\""));
        verify_feed_capture(&cap_dir, "test.hop", Some(&manifest), false).expect("conditional hop verifies");
    }

    #[test]
    fn redirect_hop_refuses_other_targets_and_second_hops() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("hop-refuse");
        let terms_dir = tmp.path().join("terms");
        write_loopback_terms(&terms_dir, "2026-11-28T00:00:00Z", "permitted");
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();

        // A 302 to another path on the same host is not the declared hop.
        let cap = tmp.path().join("wrong-path");
        let manifest = hop_manifest(srv.port, "test.hop", "/ngs/hop-wrong-path.csv", Some("/secure/ngs/wngsr.csv"));
        let res = poll_once(&manifest, &terms_dir, &cap, "test.hop", now);
        assert_eq!((res.entry.seq, res.entry.outcome.as_str()), (0, "refused{redirect_offlist}"));
        assert_eq!(srv.hits_for("/secure/ngs/other.csv?Policy=p1"), 0);
        assert_eq!(feed_entries(&cap, "test.hop").len(), 1);

        // The hop itself answering 302 is never followed further.
        let cap = tmp.path().join("again");
        let manifest = hop_manifest(srv.port, "test.hop", "/ngs/hop-again.csv", Some("/secure/ngs/again.csv"));
        let res = poll_once(&manifest, &terms_dir, &cap, "test.hop", now);
        assert_eq!((res.entry.seq, res.entry.outcome.as_str()), (1, "refused{redirect_offlist}"));
        assert_eq!(srv.hits_for("/secure/ngs/again.csv?x=1"), 1);
        assert_eq!(srv.hits_for("/secure/ngs/again.csv?x=2"), 0);
        verify_feed_capture(&cap, "test.hop", Some(&manifest), false).expect("refused second hop verifies");

        // A feed that declares no hop never follows the signed redirect.
        let cap = tmp.path().join("undeclared");
        let manifest = hop_manifest(srv.port, "test.hop", "/ngs/hop-source.csv", None);
        let res = poll_once(&manifest, &terms_dir, &cap, "test.hop", now);
        assert_eq!(res.entry.outcome, "refused{redirect_offlist}");
        assert_eq!(srv.hits_for(FIXTURE_HOP_TARGET), 0);
    }

    #[test]
    fn redirect_hop_counts_against_the_host_budget() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("hop-budget");
        let terms_dir = tmp.path().join("terms");
        let cap_dir = tmp.path().join("capture");
        write_loopback_terms(&terms_dir, "2026-11-28T00:00:00Z", "permitted");
        let manifest = hop_manifest(srv.port, "test.hop", "/ngs/hop-source.csv", Some("/secure/ngs/wngsr.csv"));
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();
        for k in 0..3 {
            assert!(poll_once(&manifest, &terms_dir, &cap_dir, "ferc.ecollection.rss", now + 10 * k).request_sent);
        }
        // The source request takes the day's last unit, so the hop is refused 345 and never sent.
        let res = poll_once(&manifest, &terms_dir, &cap_dir, "test.hop", now + 30);
        assert_eq!(res.entry.outcome, "refused{345 HostBudgetExceeded}");
        assert_eq!((res.entry.budget_before, res.entry.budget_after), (0, 0));
        assert_eq!(srv.hits_for(FIXTURE_HOP_TARGET), 0);
        verify_feed_capture(&cap_dir, "test.hop", Some(&manifest), false).expect("budget refusal verifies");
    }

    #[test]
    fn redirect_hop_receipts_reject_forgeries() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("hop-forge");
        let terms_dir = tmp.path().join("terms");
        let cap_dir = tmp.path().join("capture");
        write_loopback_terms(&terms_dir, "2026-11-28T00:00:00Z", "permitted");
        let manifest = hop_manifest(srv.port, "test.hop", "/ngs/hop-source.csv", Some("/secure/ngs/wngsr.csv"));
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();
        poll_once(&manifest, &terms_dir, &cap_dir, "test.hop", now);
        let entries = feed_entries(&cap_dir, "test.hop");
        validate_capture_receipts(&entries, "test.hop", Some(&manifest), false).expect("genuine hop log");

        type Forgery = (&'static str, fn(&mut [CaptureLogEntry]));
        let forgeries: [Forgery; 3] = [
            ("redirect names another query", |es| {
                es[0].location = Some(es[0].location.clone().unwrap().replace("Policy=p1", "Policy=p2"));
            }),
            ("hop without its redirect receipt", |es| es[0].outcome = "refused{redirect_offlist}".to_owned()),
            ("hop from a later poll", |es| {
                es[1].started_at = "2026-11-29T12:05:00Z".to_owned();
                es[1].ended_at = "2026-11-29T12:05:00Z".to_owned();
            }),
        ];
        for (label, forge) in forgeries {
            let mut forged = entries.clone();
            forge(&mut forged);
            assert!(validate_capture_receipts(&forged, "test.hop", Some(&manifest), false).is_err(), "accepted {label}");
        }
        let mut no_hop = manifest.clone();
        no_hop.feeds.get_mut("test.hop").unwrap().redirect_hop = None;
        let err = validate_capture_receipts(&entries, "test.hop", Some(&no_hop), false).unwrap_err();
        assert!(err.contains("redirect hop receipt"), "{err}");
    }

    #[test]
    fn pinned_post_sends_exact_body() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("post");
        let terms_dir = tmp.path().join("terms");
        let cap_dir = tmp.path().join("capture");
        write_loopback_terms(&terms_dir, "2026-11-28T00:00:00Z", "permitted");
        let mut manifest = build_loopback_manifest(srv.port, &[]);
        let mut feed = loopback_feed(srv.port, "test.post", "/download-p8");
        feed.cadence = "once".to_owned();
        feed.conditional_get = false;
        feed.expected_bytes = Some(FIXTURE_P8_WORKBOOK.len() as u64);
        feed.post_body = Some(FIXTURE_P8_BODY.to_owned());
        manifest.feeds.insert("test.post".to_owned(), feed);
        let now = parse_rfc3339_utc_secs("2026-11-29T12:00:00Z").unwrap();

        let res = poll_once(&manifest, &terms_dir, &cap_dir, "test.post", now);
        assert_eq!((res.entry.method.as_str(), res.entry.outcome.as_str()), ("POST", "captured"));
        assert_eq!(res.entry.sha256.as_deref(), Some(sha256::prefixed_digest(FIXTURE_P8_WORKBOOK).as_str()));
        let argv = res.entry.client_exec.clone().unwrap().argv;
        assert!(argv.windows(2).any(|w| w[0] == "--data-binary" && w[1] == FIXTURE_P8_BODY));
        assert!(argv.windows(2).any(|w| w[0] == "-H" && w[1] == "Content-Type: application/json"));
        assert_eq!(srv.hits_for("/download-p8"), 1);
        verify_feed_capture(&cap_dir, "test.post", Some(&manifest), false).expect("pinned POST verifies");

        // A receipt that claims GET, or a manifest pinning another body, does not verify.
        let entries = feed_entries(&cap_dir, "test.post");
        let mut as_get = entries.clone();
        as_get[0].method = "GET".to_owned();
        assert!(validate_capture_receipts(&as_get, "test.post", Some(&manifest), false).is_err());
        let mut other_body = manifest.clone();
        other_body.feeds.get_mut("test.post").unwrap().post_body = Some(r#"{"fileidLst":["OTHER"]}"#.to_owned());
        assert!(validate_capture_receipts(&entries, "test.post", Some(&other_body), false).is_err());

        // The server refuses another body; a 400 never becomes a capture.
        let other_cap = tmp.path().join("other-body");
        let res = poll_once(&other_body, &terms_dir, &other_cap, "test.post", now);
        assert_eq!((res.entry.outcome.as_str(), res.entry.sha256.as_deref()), ("gap{http_400}", None));
    }

    #[test]
    fn manifest_post_and_hop_rules() {
        let base = fs::read_to_string(repo_root().join("xtask/capture/feeds.toml")).unwrap();
        let with_feed = |host: &str, url: &str, extra: &str| {
            format!("{base}\n[[feed]]\nid = \"test.extra\"\nhost = \"{host}\"\nurl = \"{url}\"\nmax_retries = 3\n{extra}")
        };
        let parse = |text: String| parse_manifest_bytes(text.as_bytes(), "test-manifest");
        let post_url = "https://elibrary.ferc.gov/eLibraryWebAPI/api/File/DownloadP8File";
        let body = r#"{"fileidLst":["X"]}"#;
        let sha = sha256::prefixed_digest(body.as_bytes());
        let post = format!(
            "method = \"POST\"\npost_body = '{body}'\npost_body_sha256 = \"{sha}\"\npost_content_type = \"application/json\"\ncadence = \"once\"\nconditional_get = false\nexpected_bytes = 10\n"
        );
        let m = parse(with_feed("elibrary.ferc.gov", post_url, &post)).expect("pinned POST parses");
        assert_eq!(m.feeds["test.extra"].method(), "POST");
        assert_eq!(m.feeds["test.extra"].post_body.as_deref(), Some(body));

        let at_body = "@/etc/passwd";
        let at_sha = sha256::prefixed_digest(at_body.as_bytes());
        for (label, extra) in [
            ("body digest mismatch", post.replace(&sha, &sha256::prefixed_digest(b"other"))),
            ("conditional POST", post.replace("conditional_get = false", "conditional_get = true")),
            ("daily POST", post.replace("cadence = \"once\"", "cadence = \"daily\"")),
            ("unpinned size", post.replace("expected_bytes = 10\n", "")),
            ("non-JSON body", post.replace("application/json", "text/plain")),
            ("file-reading body", post.replace(body, at_body).replace(&sha, &at_sha)),
            ("other method", post.replace("method = \"POST\"", "method = \"PUT\"")),
            ("GET with a body", format!("cadence = \"once\"\npost_body = '{body}'\n")),
            ("hop on a POST", format!("{post}redirect_hop = \"https://elibrary.ferc.gov/other\"\n")),
        ] {
            assert!(parse(with_feed("elibrary.ferc.gov", post_url, &extra)).is_err(), "accepted {label}");
        }

        let get_url = "https://ir.eia.gov/ngs/test.csv";
        let hop = |target: &str| format!("cadence = \"weekly\"\nredirect_hop = \"{target}\"\n");
        let m = parse(with_feed("ir.eia.gov", get_url, &hop("https://ir.eia.gov/secure/ngs/test.csv"))).expect("hop parses");
        assert_eq!(m.feeds["test.extra"].redirect_hop.as_deref(), Some("https://ir.eia.gov/secure/ngs/test.csv"));
        for target in [
            "https://www.eia.gov/secure/ngs/test.csv",
            "https://ir.eia.gov/secure/ngs/test.csv?Policy=x",
            "https://ir.eia.gov/ngs/test.csv",
            "https://ir.eia.gov:8443/secure/ngs/test.csv",
        ] {
            assert!(parse(with_feed("ir.eia.gov", get_url, &hop(target))).is_err(), "accepted hop `{target}`");
        }
    }

    #[test]
    fn production_feeds_and_terms_manifest_valid() {
        let root = repo_root();
        let manifest_path = root.join("xtask/capture/feeds.toml");
        let raw = fs::read(&manifest_path).expect("xtask/capture/feeds.toml must exist");
        let manifest =
            parse_manifest_bytes(&raw, &manifest_path.display().to_string()).expect("valid feeds.toml");
        verify_client_profile(&manifest.client).expect("valid production client profile");
        assert!(!manifest.client.loopback_test_only);
        assert_eq!(manifest.feeds.len(), 11, "BD-232 allow-lists 9 GET feeds and the 2 RM26-6 workbook POSTs");
        for expected_id in [
            "ferc.ecollection.rss",
            "ferc.elibrary.rm26-6.nopr",
            "ferc.elibrary.rm26-6.final",
            "ferc.elibrary.rm26-6.nopr.workbook",
            "ferc.elibrary.rm26-6.final.workbook",
            "cer.throughput.tcpl-mainline",
            "cer.throughput.foothills",
            "cer.throughput.alliance",
            "cer.throughput.keystone",
            "cer.apportionment",
            "eia.wngsr",
        ] {
            assert!(
                manifest.feeds.contains_key(expected_id),
                "missing allow-listed feed `{expected_id}`"
            );
        }

        // Only the two workbook rows are POSTs, each pinned to its eLibrary file ID and size (owner, 2026-12-26).
        for (id, file_id, size) in [
            ("ferc.elibrary.rm26-6.nopr.workbook", "EF046C68-0F9D-CFBF-8643-9AA1BC300000", 1_108_256),
            ("ferc.elibrary.rm26-6.final.workbook", "1AE2E798-F9A4-C679-8D81-9DC0E6300000", 3_434_276),
        ] {
            let f = &manifest.feeds[id];
            assert_eq!((f.method(), f.cadence.as_str(), f.expected_bytes), ("POST", "once", Some(size)));
            assert!(f.post_body.as_deref().is_some_and(|b| b.contains(&format!("\"fileidLst\":[\"{file_id}\"]"))));
        }
        let posts = manifest.feeds.values().filter(|f| f.post_body.is_some()).count();
        assert_eq!(posts, 2, "no other feed may POST");
        // Only EIA declares a hop, to the signed path on its own host.
        let hops: Vec<(&str, &str)> = manifest.feeds.values()
            .filter_map(|f| f.redirect_hop.as_deref().map(|h| (f.id.as_str(), h)))
            .collect();
        assert_eq!(hops, [("eia.wngsr", "https://ir.eia.gov/secure/ngs/wngsr.csv")]);

        // All 4 host terms files parse. One still `unknown` fails closed (340). One that is read admits every
        // feed URL on its host (and EIA's hop path) within 90 days of `read_at`, and refuses 340 after.
        let terms_dir = root.join("xtask/capture/terms");
        let now = parse_rfc3339_utc_secs("2026-11-29T20:00:00Z").unwrap();
        for host in [
            "ecollection.ferc.gov",
            "elibrary.ferc.gov",
            "cer-rec.gc.ca",
            "ir.eia.gov",
        ] {
            let t = load_terms_reading(&terms_dir, host)
                .unwrap_or_else(|e| panic!("terms file for {host} must parse: {e}"));
            assert!(!t.fixture, "production terms file must have fixture = false");
            let ua = &manifest.client.user_agent;
            if t.automated_access == "unknown" {
                let sample_url = parse_url(&format!("https://{host}/")).unwrap();
                let err = check_terms_and_robots(Some(&t), &sample_url, ua, now)
                    .expect_err("unknown terms reading must fail closed with 340");
                assert_eq!(err.code, Some(340));
                continue;
            }
            assert!(matches!(t.automated_access.as_str(), "permitted" | "silent"), "{host}: {}", t.automated_access);
            assert_eq!(t.reader_role, "owner", "{host}: a read record is the owner's reading");
            let mut urls: Vec<String> = manifest.feeds.values().filter(|f| f.host == host).map(|f| f.url.clone()).collect();
            urls.extend(manifest.feeds.values().filter(|f| f.host == host).filter_map(|f| f.redirect_hop.clone())
                .map(|hop| format!("{hop}?Policy=p&Signature=s&Key-Pair-Id=K")));
            assert!(!urls.is_empty(), "{host} has feeds");
            for url in urls {
                let url = parse_url(&url).unwrap();
                check_terms_and_robots(Some(&t), &url, ua, t.read_at_epoch + 86_400)
                    .unwrap_or_else(|r| panic!("{host}{} refused a day after the reading: {}", url.path, r.detail));
                let expired = check_terms_and_robots(Some(&t), &url, ua, t.read_at_epoch + 91 * 86_400)
                    .expect_err("a 91-day-old reading refuses");
                assert_eq!(expired.code, Some(340));
            }
        }
    }
}
