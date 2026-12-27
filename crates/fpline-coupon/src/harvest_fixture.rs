//! Deterministic BD-283 harvest fixture hosts, 30-day reference token-bucket
//! oracle, and BD-232 `fpline.capturelog/1` bootstrap verifier (`Layer::T`, dev-only).
//!
//! Zero production crates depend on `fpline-coupon` (`INV-COUP-01`), every server
//! and fixture strictly enforces `127.0.0.1`-only addressing, and ephemeral test
//! CA keys live only in a run-local `0o700` temp directory deleted on `Drop`
//! (`INV-SUB-33`).
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fpline_core::hash::{hash, sha256_bytes};
use fpline_envelope::{JsonValue, json};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FixtureError {
    Parse(String),
    UnknownKey(String),
    NonLoopbackAddress(String),
    MissingField(String),
    Io(String),
    ReplayMismatch(String),
    BootstrapVerify {
        seq: u64,
        code: &'static str,
        detail: String,
    },
    DigestMismatch {
        path: String,
        expected: String,
        observed: String,
    },
}

impl fmt::Display for FixtureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(m) => write!(f, "fixture parse error: {m}"),
            Self::UnknownKey(k) => write!(f, "unknown scenario key `{k}`"),
            Self::NonLoopbackAddress(a) => write!(f, "non-loopback address refused: `{a}`"),
            Self::MissingField(k) => write!(f, "missing required fixture field `{k}`"),
            Self::Io(m) => write!(f, "fixture I/O error: {m}"),
            Self::ReplayMismatch(m) => write!(f, "30-day replay mismatch: {m}"),
            Self::BootstrapVerify { seq, code, detail } => {
                write!(f, "bootstrap verify failed at seq {seq} ({code}): {detail}")
            }
            Self::DigestMismatch { path, expected, observed } => {
                write!(f, "digest mismatch for `{path}`: expected {expected}, observed {observed}")
            }
        }
    }
}

impl std::error::Error for FixtureError {}

pub fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn sha256_prefixed(bytes: &[u8]) -> String {
    format!("sha256:{}", hex_lower(&sha256_bytes(bytes)))
}

pub fn blake3_prefixed(bytes: &[u8]) -> String {
    format!("blake3:{}", hash(bytes).to_hex())
}

// ============================================================================
// Strict Scenario TOML Parser & Deterministic Response Selector
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostSpec {
    pub alias: String,
    pub host_class: String,
    pub robots_txt: String,
    pub terms_path: String,
    pub terms_body: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResponseSpec {
    pub host_alias: String,
    pub path: String,
    pub ordinal: u64,
    pub status: u16,
    pub content_type: String,
    pub body: String,
    pub retry_after: Option<String>,
    pub location: Option<String>,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub declared_content_length: Option<u64>,
    pub truncate_bytes: Option<usize>,
    pub delay_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenarioEvent {
    pub day: u32,
    pub kind: String,
    pub host_alias: String,
    pub detail: String,
    pub new_body: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scenario {
    pub schema: String,
    pub scenario_id: String,
    pub bind_host: String,
    pub description: String,
    pub hosts: Vec<HostSpec>,
    pub responses: Vec<ResponseSpec>,
    pub events: Vec<ScenarioEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedResponse {
    pub status: u16,
    pub content_type: String,
    pub headers: Vec<(String, String)>,
    pub body_bytes: Vec<u8>,
    pub declared_content_length: u64,
    pub delay_ms: u64,
}

fn check_loopback_url_or_path(raw: &str) -> Result<(), FixtureError> {
    if raw.starts_with('/') && !raw.starts_with("//") {
        return Ok(());
    }
    let rest = raw
        .strip_prefix("http://")
        .or_else(|| raw.strip_prefix("https://"))
        .ok_or_else(|| FixtureError::NonLoopbackAddress(raw.to_owned()))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('@') {
        return Err(FixtureError::NonLoopbackAddress(raw.to_owned()));
    }
    let host = authority.split(':').next().unwrap_or("");
    if host != "127.0.0.1" {
        return Err(FixtureError::NonLoopbackAddress(raw.to_owned()));
    }
    Ok(())
}

fn unescape_toml_string(raw: &str) -> Result<String, FixtureError> {
    let trimmed = raw.trim();
    if !trimmed.starts_with('"') || !trimmed.ends_with('"') || trimmed.len() < 2 {
        return Err(FixtureError::Parse(format!("expected quoted TOML string, got `{trimmed}`")));
    }
    let inner = &trimmed[1..trimmed.len() - 1];
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    return Err(FixtureError::Parse(format!("unsupported escape `\\{other}`")));
                }
                None => return Err(FixtureError::Parse("dangling backslash in TOML string".into())),
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

fn parse_toml_u64(raw: &str, key: &str) -> Result<u64, FixtureError> {
    raw.trim()
        .parse::<u64>()
        .map_err(|_| FixtureError::Parse(format!("invalid integer for `{key}`: `{raw}`")))
}

fn req_map_str(m: &BTreeMap<String, String>, key: &str) -> Result<String, FixtureError> {
    let v = m.get(key).ok_or_else(|| FixtureError::MissingField(key.to_owned()))?;
    unescape_toml_string(v)
}

fn opt_map_str(m: &BTreeMap<String, String>, key: &str) -> Result<Option<String>, FixtureError> {
    m.get(key).map(|v| unescape_toml_string(v)).transpose()
}

fn check_allowed_keys(
    m: &BTreeMap<String, String>,
    allowed: &[&str],
) -> Result<(), FixtureError> {
    for k in m.keys() {
        if !allowed.iter().any(|a| a == k) {
            return Err(FixtureError::UnknownKey(k.clone()));
        }
    }
    Ok(())
}

impl Scenario {
    pub fn load_file(path: &Path) -> Result<Self, FixtureError> {
        let text = fs::read_to_string(path)
            .map_err(|e| FixtureError::Io(format!("read {}: {e}", path.display())))?;
        Self::parse(&text)
    }

    pub fn parse(src: &str) -> Result<Self, FixtureError> {
        enum Section {
            Top,
            Host(BTreeMap<String, String>),
            Response(BTreeMap<String, String>),
            Event(BTreeMap<String, String>),
        }

        let mut top = BTreeMap::new();
        let mut raw_hosts = Vec::new();
        let mut raw_responses = Vec::new();
        let mut raw_events = Vec::new();
        let mut current = Section::Top;

        let flush = |sec: Section,
                     hosts: &mut Vec<BTreeMap<String, String>>,
                     resps: &mut Vec<BTreeMap<String, String>>,
                     evs: &mut Vec<BTreeMap<String, String>>| {
            match sec {
                Section::Top => {}
                Section::Host(m) => hosts.push(m),
                Section::Response(m) => resps.push(m),
                Section::Event(m) => evs.push(m),
            }
        };

        for (idx, raw_line) in src.lines().enumerate() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line.starts_with("[[") && line.ends_with("]]") {
                flush(current, &mut raw_hosts, &mut raw_responses, &mut raw_events);
                let name = &line[2..line.len() - 2].trim();
                current = match *name {
                    "hosts" => Section::Host(BTreeMap::new()),
                    "responses" => Section::Response(BTreeMap::new()),
                    "events" => Section::Event(BTreeMap::new()),
                    other => return Err(FixtureError::UnknownKey(format!("[[{other}]]"))),
                };
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                return Err(FixtureError::Parse(format!("line {} missing `=`", idx + 1)));
            };
            let key = k.trim().to_owned();
            let val = v.trim().to_owned();
            let target = match &mut current {
                Section::Top => &mut top,
                Section::Host(m) | Section::Response(m) | Section::Event(m) => m,
            };
            if target.insert(key.clone(), val).is_some() {
                return Err(FixtureError::Parse(format!("duplicate key `{key}` on line {}", idx + 1)));
            }
        }
        flush(current, &mut raw_hosts, &mut raw_responses, &mut raw_events);

        check_allowed_keys(&top, &["schema", "scenario_id", "bind_host", "description"])?;
        let schema = req_map_str(&top, "schema")?;
        if schema != "fpline.harvest_scenario/1" {
            return Err(FixtureError::Parse(format!("unexpected scenario schema `{schema}`")));
        }
        let scenario_id = req_map_str(&top, "scenario_id")?;
        let bind_host = req_map_str(&top, "bind_host")?;
        if bind_host != "127.0.0.1" {
            return Err(FixtureError::NonLoopbackAddress(bind_host));
        }
        let description = req_map_str(&top, "description")?;

        let mut hosts = Vec::with_capacity(raw_hosts.len());
        let mut host_aliases = BTreeSet::new();
        for hm in raw_hosts {
            check_allowed_keys(&hm, &["alias", "host_class", "robots_txt", "terms_path", "terms_body"])?;
            let alias = req_map_str(&hm, "alias")?;
            if alias.contains('/') || alias.contains(':') {
                return Err(FixtureError::Parse(format!("invalid host alias `{alias}`")));
            }
            host_aliases.insert(alias.clone());
            hosts.push(HostSpec {
                alias,
                host_class: req_map_str(&hm, "host_class")?,
                robots_txt: req_map_str(&hm, "robots_txt")?,
                terms_path: req_map_str(&hm, "terms_path")?,
                terms_body: req_map_str(&hm, "terms_body")?,
            });
        }
        if hosts.is_empty() {
            return Err(FixtureError::MissingField("[[hosts]]".into()));
        }

        let mut responses = Vec::with_capacity(raw_responses.len());
        for rm in raw_responses {
            check_allowed_keys(
                &rm,
                &[
                    "host_alias",
                    "path",
                    "ordinal",
                    "status",
                    "content_type",
                    "body",
                    "retry_after",
                    "location",
                    "etag",
                    "last_modified",
                    "declared_content_length",
                    "truncate_bytes",
                    "delay_ms",
                ],
            )?;
            let host_alias = req_map_str(&rm, "host_alias")?;
            if !host_aliases.contains(&host_alias) {
                return Err(FixtureError::Parse(format!("response references unknown host_alias `{host_alias}`")));
            }
            let path = req_map_str(&rm, "path")?;
            if !path.starts_with('/') {
                return Err(FixtureError::Parse(format!("response path must start with `/`: `{path}`")));
            }
            let ordinal = match rm.get("ordinal") {
                Some(v) if v.trim() == "\"*\"" => 0,
                Some(v) => parse_toml_u64(v, "ordinal")?,
                None => return Err(FixtureError::MissingField("ordinal".into())),
            };
            let status_u64 = parse_toml_u64(
                rm.get("status").ok_or_else(|| FixtureError::MissingField("status".into()))?,
                "status",
            )?;
            let status = u16::try_from(status_u64)
                .map_err(|_| FixtureError::Parse(format!("status out of range: {status_u64}")))?;
            let location = opt_map_str(&rm, "location")?;
            if let Some(ref loc) = location {
                check_loopback_url_or_path(loc)?;
            }
            let declared_content_length = rm
                .get("declared_content_length")
                .map(|v| parse_toml_u64(v, "declared_content_length"))
                .transpose()?;
            let truncate_bytes = rm
                .get("truncate_bytes")
                .map(|v| parse_toml_u64(v, "truncate_bytes").map(|n| n as usize))
                .transpose()?;
            let delay_ms = rm
                .get("delay_ms")
                .map(|v| parse_toml_u64(v, "delay_ms"))
                .transpose()?
                .unwrap_or(0);
            responses.push(ResponseSpec {
                host_alias,
                path,
                ordinal,
                status,
                content_type: opt_map_str(&rm, "content_type")?.unwrap_or_else(|| "text/plain".into()),
                body: opt_map_str(&rm, "body")?.unwrap_or_default(),
                retry_after: opt_map_str(&rm, "retry_after")?,
                location,
                etag: opt_map_str(&rm, "etag")?,
                last_modified: opt_map_str(&rm, "last_modified")?,
                declared_content_length,
                truncate_bytes,
                delay_ms,
            });
        }

        let mut events = Vec::with_capacity(raw_events.len());
        for em in raw_events {
            check_allowed_keys(&em, &["day", "kind", "host_alias", "detail", "new_body"])?;
            let day = u32::try_from(parse_toml_u64(
                em.get("day").ok_or_else(|| FixtureError::MissingField("day".into()))?,
                "day",
            )?)
            .map_err(|_| FixtureError::Parse("day out of range".into()))?;
            let host_alias = req_map_str(&em, "host_alias")?;
            if !host_aliases.contains(&host_alias) {
                return Err(FixtureError::Parse(format!("event references unknown host_alias `{host_alias}`")));
            }
            events.push(ScenarioEvent {
                day,
                kind: req_map_str(&em, "kind")?,
                host_alias,
                detail: req_map_str(&em, "detail")?,
                new_body: opt_map_str(&em, "new_body")?,
            });
        }

        Ok(Self {
            schema,
            scenario_id,
            bind_host,
            description,
            hosts,
            responses,
            events,
        })
    }

    pub fn default_host_alias(&self) -> &str {
        &self.hosts[0].alias
    }

    /// Pure deterministic response selection by `(host_alias, path, ordinal)`.
    pub fn select_response(&self, host_alias: &str, path: &str, ordinal: u64) -> SelectedResponse {
        let chosen = self
            .responses
            .iter()
            .find(|r| r.host_alias == host_alias && r.path == path && r.ordinal == ordinal)
            .or_else(|| {
                self.responses
                    .iter()
                    .find(|r| r.host_alias == host_alias && r.path == path && r.ordinal == 0)
            })
            .or_else(|| {
                self.responses
                    .iter()
                    .filter(|r| r.host_alias == host_alias && r.path == path)
                    .max_by_key(|r| r.ordinal)
            });

        let Some(spec) = chosen else {
            if let Some(host) = self.hosts.iter().find(|h| h.alias == host_alias) {
                if path == "/robots.txt" {
                    let bytes = host.robots_txt.as_bytes().to_vec();
                    let len = bytes.len() as u64;
                    return SelectedResponse {
                        status: 200,
                        content_type: "text/plain".into(),
                        headers: vec![("Content-Type".into(), "text/plain".into())],
                        body_bytes: bytes,
                        declared_content_length: len,
                        delay_ms: 0,
                    };
                }
                if path == host.terms_path {
                    let bytes = host.terms_body.as_bytes().to_vec();
                    let len = bytes.len() as u64;
                    return SelectedResponse {
                        status: 200,
                        content_type: "text/plain".into(),
                        headers: vec![("Content-Type".into(), "text/plain".into())],
                        body_bytes: bytes,
                        declared_content_length: len,
                        delay_ms: 0,
                    };
                }
            }
            let body = b"not found".to_vec();
            return SelectedResponse {
                status: 404,
                content_type: "text/plain".into(),
                headers: vec![("Content-Type".into(), "text/plain".into())],
                declared_content_length: body.len() as u64,
                body_bytes: body,
                delay_ms: 0,
            };
        };

        let mut body_bytes = spec.body.as_bytes().to_vec();
        if let Some(cap) = spec.truncate_bytes
            && cap < body_bytes.len()
        {
            body_bytes.truncate(cap);
        }
        let declared_content_length = spec
            .declared_content_length
            .unwrap_or(body_bytes.len() as u64);
        let mut headers = vec![("Content-Type".into(), spec.content_type.clone())];
        if let Some(ref ra) = spec.retry_after {
            headers.push(("Retry-After".into(), ra.clone()));
        }
        if let Some(ref loc) = spec.location {
            headers.push(("Location".into(), loc.clone()));
        }
        if let Some(ref et) = spec.etag {
            headers.push(("ETag".into(), et.clone()));
        }
        if let Some(ref lm) = spec.last_modified {
            headers.push(("Last-Modified".into(), lm.clone()));
        }
        SelectedResponse {
            status: spec.status,
            content_type: spec.content_type.clone(),
            headers,
            body_bytes,
            declared_content_length,
            delay_ms: spec.delay_ms,
        }
    }
}

// ============================================================================
// Retry-After Parser (Integer Seconds & RFC 9110 IMF-fixdate HTTP-Date)
// ============================================================================

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = y - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m_i = i64::from(m);
    let d_i = i64::from(d);
    let doy = (153 * (m_i + if m > 2 { -3 } else { 9 }) + 2) / 5 + d_i - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Parse `Retry-After` as either integer delta-seconds or IMF-fixdate HTTP-date
/// (e.g. `Wed, 21 Oct 2026 07:28:00 GMT`), returning delta seconds relative to `now_unix_secs`.
pub fn parse_retry_after_secs(header: &str, now_unix_secs: i64) -> Result<u64, FixtureError> {
    let s = header.trim();
    if let Ok(secs) = s.parse::<u64>() {
        return Ok(secs);
    }
    // IMF-fixdate: "Day, DD Mon YYYY HH:MM:SS GMT"
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() != 6 || parts[5] != "GMT" {
        return Err(FixtureError::Parse(format!("invalid Retry-After `{header}`")));
    }
    let day: u32 = parts[1]
        .parse()
        .map_err(|_| FixtureError::Parse(format!("invalid HTTP-date day in `{header}`")))?;
    let month: u32 = match parts[2] {
        "Jan" => 1,
        "Feb" => 2,
        "Mar" => 3,
        "Apr" => 4,
        "May" => 5,
        "Jun" => 6,
        "Jul" => 7,
        "Aug" => 8,
        "Sep" => 9,
        "Oct" => 10,
        "Nov" => 11,
        "Dec" => 12,
        _ => return Err(FixtureError::Parse(format!("invalid HTTP-date month in `{header}`"))),
    };
    let year: i64 = parts[3]
        .parse()
        .map_err(|_| FixtureError::Parse(format!("invalid HTTP-date year in `{header}`")))?;
    let hms: Vec<&str> = parts[4].split(':').collect();
    if hms.len() != 3 {
        return Err(FixtureError::Parse(format!("invalid HTTP-date time in `{header}`")));
    }
    let hh: i64 = hms[0].parse().map_err(|_| FixtureError::Parse("bad hour".into()))?;
    let mm: i64 = hms[1].parse().map_err(|_| FixtureError::Parse("bad minute".into()))?;
    let ss: i64 = hms[2].parse().map_err(|_| FixtureError::Parse("bad second".into()))?;
    if !(1..=31).contains(&day) || !(0..24).contains(&hh) || !(0..60).contains(&mm) || !(0..60).contains(&ss) {
        return Err(FixtureError::Parse(format!("out-of-range HTTP-date `{header}`")));
    }
    let target = days_from_civil(year, month, day) * 86_400 + hh * 3600 + mm * 60 + ss;
    Ok(target.saturating_sub(now_unix_secs).max(0) as u64)
}

// ============================================================================
// Ephemeral Run-Local Test CA (INV-SUB-33: Never Stored Under Repo, Removed on Drop)
// ============================================================================

#[derive(Debug)]
pub struct EphemeralCa {
    dir: PathBuf,
    ca_cert: PathBuf,
    ca_key: PathBuf,
    leaf_cert: PathBuf,
    leaf_key: PathBuf,
}

impl EphemeralCa {
    /// Generate an ephemeral EC P-256 CA + loopback leaf cert strictly outside `repo_root`
    /// (`INV-SUB-33`). If `TMPDIR` / `std::env::temp_dir()` resolves inside `repo_root` (for
    /// example under a repo-local build sandbox), falls back to `/tmp` on Unix while still
    /// strictly enforcing the post-creation canonical path check.
    pub fn generate_outside_repo(repo_root: &Path) -> Result<Self, FixtureError> {
        let canon_repo = fs::canonicalize(repo_root).ok();
        let mut candidates = vec![std::env::temp_dir()];
        #[cfg(unix)]
        {
            candidates.push(PathBuf::from("/tmp"));
        }
        let chosen = candidates
            .into_iter()
            .find(|cand| {
                let Ok(canon_cand) = fs::canonicalize(cand) else {
                    return false;
                };
                canon_repo
                    .as_ref()
                    .is_none_or(|repo| !canon_cand.starts_with(repo))
            })
            .ok_or_else(|| {
                FixtureError::Io(
                    "INV-SUB-33 violation: no temporary directory outside repository".into(),
                )
            })?;
        Self::generate_in_base_outside_repo(&chosen, repo_root)
    }

    /// Generate an ephemeral EC P-256 CA under `base_dir`, refusing if `base_dir` resolves
    /// inside `repo_root` (`INV-SUB-33`).
    pub fn generate_in_base_outside_repo(
        base_dir: &Path,
        repo_root: &Path,
    ) -> Result<Self, FixtureError> {
        if let (Ok(canon_base), Ok(canon_repo)) =
            (fs::canonicalize(base_dir), fs::canonicalize(repo_root))
            && canon_base.starts_with(&canon_repo)
        {
            return Err(FixtureError::Io(
                "INV-SUB-33 violation: ephemeral CA directory resolved inside repository".into(),
            ));
        }
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = base_dir.join(format!(
            "fpline-bd283-ca-{}-{}-{seq}",
            std::process::id(),
            nanos & 0xffff_ffff
        ));
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            fs::DirBuilder::new()
                .mode(0o700)
                .create(&dir)
                .map_err(|e| FixtureError::Io(format!("create ephemeral CA dir: {e}")))?;
        }
        #[cfg(not(unix))]
        {
            fs::create_dir_all(&dir)
                .map_err(|e| FixtureError::Io(format!("create ephemeral CA dir: {e}")))?;
        }
        let canon_dir = fs::canonicalize(&dir)
            .map_err(|e| FixtureError::Io(format!("canonicalize CA dir: {e}")))?;
        if let Ok(canon_repo) = fs::canonicalize(repo_root)
            && canon_dir.starts_with(&canon_repo)
        {
            let _ = fs::remove_dir_all(&dir);
            return Err(FixtureError::Io(
                "INV-SUB-33 violation: ephemeral CA directory resolved inside repository".into(),
            ));
        }

        let ca_key = dir.join("ca.key");
        let ca_cert = dir.join("ca.pem");
        let leaf_key = dir.join("leaf.key");
        let leaf_csr = dir.join("leaf.csr");
        let leaf_cert = dir.join("leaf.pem");
        let ext_cfg = dir.join("san.cnf");
        fs::write(&ext_cfg, "subjectAltName=IP:127.0.0.1,DNS:localhost\n")
            .map_err(|e| FixtureError::Io(format!("write san.cnf: {e}")))?;

        let run_ssl = |args: &[&str]| -> Result<(), FixtureError> {
            let out = Command::new("openssl")
                .args(args)
                .output()
                .map_err(|e| FixtureError::Io(format!("spawn openssl: {e}")))?;
            if !out.status.success() {
                return Err(FixtureError::Io(format!(
                    "openssl {:?} failed: {}",
                    args,
                    String::from_utf8_lossy(&out.stderr)
                )));
            }
            Ok(())
        };

        let ca_key_s = ca_key.to_string_lossy().into_owned();
        let ca_cert_s = ca_cert.to_string_lossy().into_owned();
        let leaf_key_s = leaf_key.to_string_lossy().into_owned();
        let leaf_csr_s = leaf_csr.to_string_lossy().into_owned();
        let leaf_cert_s = leaf_cert.to_string_lossy().into_owned();
        let ext_cfg_s = ext_cfg.to_string_lossy().into_owned();

        let init = (|| -> Result<(), FixtureError> {
            run_ssl(&[
                "req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1",
                "-nodes", "-days", "1", "-subj", "/CN=fpline-bd283-ephemeral-ca",
                "-keyout", &ca_key_s, "-out", &ca_cert_s,
            ])?;
            run_ssl(&[
                "req", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1",
                "-nodes", "-subj", "/CN=127.0.0.1",
                "-keyout", &leaf_key_s, "-out", &leaf_csr_s,
            ])?;
            run_ssl(&[
                "x509", "-req", "-in", &leaf_csr_s, "-CA", &ca_cert_s, "-CAkey", &ca_key_s,
                "-CAcreateserial", "-out", &leaf_cert_s, "-days", "1", "-extfile", &ext_cfg_s,
            ])?;
            Ok(())
        })();
        if let Err(err) = init {
            let _ = fs::remove_dir_all(&dir);
            return Err(err);
        }
        Ok(Self { dir, ca_cert, ca_key, leaf_cert, leaf_key })
    }

    pub fn dir(&self) -> &Path { &self.dir }
    pub fn ca_cert_path(&self) -> &Path { &self.ca_cert }
    pub fn ca_key_path(&self) -> &Path { &self.ca_key }
    pub fn leaf_cert_path(&self) -> &Path { &self.leaf_cert }
    pub fn leaf_key_path(&self) -> &Path { &self.leaf_key }
}

impl Drop for EphemeralCa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

// ============================================================================
// Ground-Truth NDJSON Request Record & Deterministic Loopback Server
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestRecord {
    pub ordinal: u64,
    pub host_alias: String,
    pub method: String,
    pub path: String,
    pub query: String,
    pub user_agent: String,
    pub if_none_match: Option<String>,
    pub if_modified_since: Option<String>,
    pub status: u16,
    pub response_sha256: String,
    pub response_bytes: usize,
    pub delay_ms: u64,
}

impl RequestRecord {
    pub fn to_json_line(&self) -> Result<String, FixtureError> {
        let obj = BTreeMap::from([
            ("delay_ms".into(), JsonValue::unsigned(self.delay_ms)),
            ("host_alias".into(), JsonValue::string(&self.host_alias)),
            (
                "if_modified_since".into(),
                self.if_modified_since
                    .as_deref()
                    .map_or(JsonValue::Null, JsonValue::string),
            ),
            (
                "if_none_match".into(),
                self.if_none_match
                    .as_deref()
                    .map_or(JsonValue::Null, JsonValue::string),
            ),
            ("method".into(), JsonValue::string(&self.method)),
            ("ordinal".into(), JsonValue::unsigned(self.ordinal)),
            ("path".into(), JsonValue::string(&self.path)),
            ("query".into(), JsonValue::string(&self.query)),
            ("response_bytes".into(), JsonValue::unsigned(self.response_bytes as u64)),
            ("response_sha256".into(), JsonValue::string(&self.response_sha256)),
            ("status".into(), JsonValue::unsigned(u64::from(self.status))),
            ("user_agent".into(), JsonValue::string(&self.user_agent)),
        ]);
        let bytes = json::encode_object(&obj)
            .map_err(|e| FixtureError::Parse(format!("encode RequestRecord: {e}")))?;
        String::from_utf8(bytes).map_err(|e| FixtureError::Parse(format!("utf8: {e}")))
    }
}

pub struct LoopbackFixtureHost {
    scenario: Scenario,
    listener: TcpListener,
    record_path: PathBuf,
    ordinals: BTreeMap<(String, String), u64>,
    total_served: u64,
}

impl LoopbackFixtureHost {
    pub fn bind(scenario: Scenario, port: u16, record_path: PathBuf) -> Result<Self, FixtureError> {
        if scenario.bind_host != "127.0.0.1" {
            return Err(FixtureError::NonLoopbackAddress(scenario.bind_host));
        }
        let addr: SocketAddr = format!("127.0.0.1:{port}")
            .parse()
            .map_err(|e| FixtureError::Parse(format!("bad loopback socket addr: {e}")))?;
        let listener = TcpListener::bind(addr)
            .map_err(|e| FixtureError::Io(format!("bind {addr}: {e}")))?;
        if let Some(parent) = record_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .map_err(|e| FixtureError::Io(format!("create record dir: {e}")))?;
        }
        File::create(&record_path)
            .map_err(|e| FixtureError::Io(format!("init record {}: {e}", record_path.display())))?;
        Ok(Self {
            scenario,
            listener,
            record_path,
            ordinals: BTreeMap::new(),
            total_served: 0,
        })
    }

    pub fn local_addr(&self) -> Result<SocketAddr, FixtureError> {
        self.listener
            .local_addr()
            .map_err(|e| FixtureError::Io(format!("local_addr: {e}")))
    }

    pub fn serve_n(&mut self, max_requests: u64) -> Result<Vec<RequestRecord>, FixtureError> {
        let mut records = Vec::with_capacity(max_requests as usize);
        while self.total_served < max_requests {
            let (mut stream, peer) = self
                .listener
                .accept()
                .map_err(|e| FixtureError::Io(format!("accept: {e}")))?;
            if !peer.ip().is_loopback() {
                return Err(FixtureError::NonLoopbackAddress(peer.to_string()));
            }
            let rec = self.handle_connection(&mut stream)?;
            records.push(rec);
            self.total_served += 1;
        }
        Ok(records)
    }

    fn handle_connection(&mut self, stream: &mut TcpStream) -> Result<RequestRecord, FixtureError> {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
        let mut reader = BufReader::new(
            stream
                .try_clone()
                .map_err(|e| FixtureError::Io(format!("clone tcp stream: {e}")))?,
        );
        let mut req_line = String::new();
        reader
            .read_line(&mut req_line)
            .map_err(|e| FixtureError::Io(format!("read request line: {e}")))?;
        if req_line.trim().is_empty() {
            return Err(FixtureError::Parse("empty HTTP request line".into()));
        }
        let mut parts = req_line.split_whitespace();
        let method = parts.next().unwrap_or("GET").to_owned();
        let target = parts.next().unwrap_or("/");
        let (path, query) = match target.split_once('?') {
            Some((p, q)) => (p.to_owned(), q.to_owned()),
            None => (target.to_owned(), String::new()),
        };

        let mut headers: BTreeMap<String, String> = BTreeMap::new();
        loop {
            let mut line = String::new();
            let n = reader
                .read_line(&mut line)
                .map_err(|e| FixtureError::Io(format!("read header line: {e}")))?;
            if n == 0 || line == "\r\n" || line == "\n" {
                break;
            }
            if let Some((k, v)) = line.split_once(':') {
                headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
            }
        }

        let host_alias = headers
            .get("x-fixture-host")
            .filter(|h| self.scenario.hosts.iter().any(|hs| &hs.alias == *h))
            .or_else(|| {
                headers
                    .get("host")
                    .and_then(|h| h.split(':').next())
                    .filter(|h| self.scenario.hosts.iter().any(|hs| hs.alias == *h))
                    .and_then(|_| headers.get("host"))
            })
            .map(|h| h.split(':').next().unwrap_or(h).to_owned())
            .unwrap_or_else(|| self.scenario.default_host_alias().to_owned());

        let key = (host_alias.clone(), path.clone());
        let ord = self.ordinals.entry(key).or_insert(0);
        *ord += 1;
        let ordinal = *ord;

        let resp = self.scenario.select_response(&host_alias, &path, ordinal);
        if resp.delay_ms > 0 {
            std::thread::sleep(Duration::from_millis(resp.delay_ms));
        }

        let reason = match resp.status {
            200 => "OK",
            301 => "Moved Permanently",
            302 => "Found",
            304 => "Not Modified",
            401 => "Unauthorized",
            403 => "Forbidden",
            404 => "Not Found",
            429 => "Too Many Requests",
            503 => "Service Unavailable",
            _ => "Fixture",
        };
        let mut head = format!(
            "HTTP/1.1 {} {}\r\nContent-Length: {}\r\nConnection: close\r\n",
            resp.status, reason, resp.declared_content_length
        );
        for (hk, hv) in &resp.headers {
            head.push_str(&format!("{hk}: {hv}\r\n"));
        }
        head.push_str("\r\n");
        stream
            .write_all(head.as_bytes())
            .and_then(|()| stream.write_all(&resp.body_bytes))
            .and_then(|()| stream.flush())
            .map_err(|e| FixtureError::Io(format!("write HTTP response: {e}")))?;

        let rec = RequestRecord {
            ordinal,
            host_alias,
            method,
            path,
            query,
            user_agent: headers.get("user-agent").cloned().unwrap_or_default(),
            if_none_match: headers.get("if-none-match").cloned(),
            if_modified_since: headers.get("if-modified-since").cloned(),
            status: resp.status,
            response_sha256: sha256_prefixed(&resp.body_bytes),
            response_bytes: resp.body_bytes.len(),
            delay_ms: resp.delay_ms,
        };
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.record_path)
            .map_err(|e| FixtureError::Io(format!("open record file: {e}")))?;
        let line = rec.to_json_line()?;
        writeln!(f, "{line}").map_err(|e| FixtureError::Io(format!("append record: {e}")))?;
        f.sync_all().map_err(|e| FixtureError::Io(format!("sync record: {e}")))?;
        Ok(rec)
    }
}

/// Dev-only CLI entrypoint invoked by compiled probe (`BD-283`).
pub fn run_fixture_host_cli(args: &[String]) -> Result<i32, FixtureError> {
    let mut scenario_path: Option<PathBuf> = None;
    let mut record_path: Option<PathBuf> = None;
    let mut port: u16 = 0;
    let mut max_requests: u64 = 1;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--scenario" if i + 1 < args.len() => {
                scenario_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--port" if i + 1 < args.len() => {
                port = args[i + 1]
                    .parse::<u16>()
                    .map_err(|_| FixtureError::Parse(format!("invalid --port `{}`", args[i + 1])))?;
                i += 2;
            }
            "--record" if i + 1 < args.len() => {
                record_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--max-requests" if i + 1 < args.len() => {
                max_requests = args[i + 1]
                    .parse::<u64>()
                    .map_err(|_| FixtureError::Parse("invalid --max-requests".into()))?;
                i += 2;
            }
            other => return Err(FixtureError::UnknownKey(other.to_owned())),
        }
    }
    let scenario = Scenario::load_file(
        &scenario_path.ok_or_else(|| FixtureError::MissingField("--scenario".into()))?,
    )?;
    let record = record_path.ok_or_else(|| FixtureError::MissingField("--record".into()))?;
    let mut host = LoopbackFixtureHost::bind(scenario, port, record)?;
    let bound = host.local_addr()?;
    println!("PORT={}", bound.port());
    let _ = std::io::stdout().flush();
    host.serve_n(max_requests)?;
    Ok(0)
}

// ============================================================================
// Independent Exact-Rational Reference Token Bucket Oracle (30-Day Replay)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExactRat {
    pub num: i128,
    pub den: i128,
}

fn gcd_i128(a: i128, b: i128) -> i128 {
    let mut x = a.unsigned_abs();
    let mut y = b.unsigned_abs();
    while y != 0 {
        let t = x % y;
        x = y;
        y = t;
    }
    if x == 0 { 1 } else { i128::try_from(x).unwrap_or(1) }
}

impl ExactRat {
    pub fn new(num: i128, den: i128) -> Self {
        assert!(den > 0, "denominator must be positive");
        let g = gcd_i128(num, den);
        Self { num: num / g, den: den / g }
    }
    pub fn from_int(v: i128) -> Self { Self { num: v, den: 1 } }
    #[allow(clippy::should_implement_trait)]
    pub fn add(self, other: Self) -> Self {
        Self::new(self.num * other.den + other.num * self.den, self.den * other.den)
    }
    #[allow(clippy::should_implement_trait)]
    pub fn sub(self, other: Self) -> Self {
        Self::new(self.num * other.den - other.num * self.den, self.den * other.den)
    }
    #[allow(clippy::should_implement_trait)]
    pub fn mul(self, other: Self) -> Self {
        Self::new(self.num * other.num, self.den * other.den)
    }
    pub fn le(self, other: Self) -> bool {
        self.num * other.den <= other.num * self.den
    }
    pub fn min(self, other: Self) -> Self {
        if self.le(other) { self } else { other }
    }
}

/// Independent reference token bucket (`b_h + r_h * Δt`, exact rational arithmetic).
/// Intentionally separate from `fpline-harvest::governor`.
#[derive(Debug, Clone)]
pub struct ReferenceTokenBucket {
    pub rate: ExactRat,
    pub burst: ExactRat,
    pub tokens: ExactRat,
    pub last_ms: i64,
}

impl ReferenceTokenBucket {
    pub fn new(rate_num: i128, rate_den: i128, burst: i128) -> Self {
        let b = ExactRat::from_int(burst);
        Self {
            rate: ExactRat::new(rate_num, rate_den),
            burst: b,
            tokens: b,
            last_ms: 0,
        }
    }

    pub fn refill_to(&mut self, at_ms: i64) -> ExactRat {
        let dt_ms = (at_ms - self.last_ms).max(0) as i128;
        let gained = self.rate.mul(ExactRat::new(dt_ms, 1000));
        self.tokens = self.tokens.add(gained).min(self.burst);
        self.last_ms = at_ms;
        self.tokens
    }

    pub fn try_take(&mut self, at_ms: i64) -> (bool, ExactRat, ExactRat) {
        let before = self.refill_to(at_ms);
        let one = ExactRat::from_int(1);
        if one.le(before) {
            self.tokens = before.sub(one);
            (true, before, self.tokens)
        } else {
            (false, before, before)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replay30dResult {
    pub total_requests: usize,
    pub admitted: usize,
    pub refused_policy_or_cooldown: usize,
    pub over_budget: usize,
    pub coverage_advances: usize,
}

fn j_obj<'a>(v: &'a JsonValue, ctx: &str) -> Result<&'a BTreeMap<String, JsonValue>, FixtureError> {
    match v {
        JsonValue::Object(m) => Ok(m),
        _ => Err(FixtureError::Parse(format!("expected JSON object at {ctx}"))),
    }
}

fn j_str<'a>(m: &'a BTreeMap<String, JsonValue>, k: &str) -> Result<&'a str, FixtureError> {
    m.get(k)
        .and_then(JsonValue::as_str)
        .ok_or_else(|| FixtureError::MissingField(k.to_owned()))
}

fn j_i64(m: &BTreeMap<String, JsonValue>, k: &str) -> Result<i64, FixtureError> {
    match m.get(k) {
        Some(JsonValue::Number(s)) => s
            .parse::<i64>()
            .map_err(|_| FixtureError::Parse(format!("invalid i64 `{k}`: `{s}`"))),
        _ => Err(FixtureError::MissingField(k.to_owned())),
    }
}

pub fn verify_replay_30d(replay_dir: &Path) -> Result<Replay30dResult, FixtureError> {
    let corpus_bytes = fs::read(replay_dir.join("corpus.json"))
        .map_err(|e| FixtureError::Io(format!("read corpus.json: {e}")))?;
    let traj_text = fs::read_to_string(replay_dir.join("expected_trajectory.ndjson"))
        .map_err(|e| FixtureError::Io(format!("read expected_trajectory.ndjson: {e}")))?;
    let corpus_v = json::parse(&corpus_bytes)
        .map_err(|e| FixtureError::Parse(format!("parse corpus.json: {e}")))?;
    let root = j_obj(&corpus_v, "corpus")?;

    let mut buckets: BTreeMap<String, (ReferenceTokenBucket, i64)> = BTreeMap::new();
    let Some(JsonValue::Array(hosts)) = root.get("hosts") else {
        return Err(FixtureError::MissingField("hosts".into()));
    };
    for h in hosts {
        let hm = j_obj(h, "host")?;
        let alias = j_str(hm, "alias")?.to_owned();
        let rate_num = j_i64(hm, "rate_num")?;
        let rate_den = j_i64(hm, "rate_den")?;
        let burst = j_i64(hm, "burst")?;
        if rate_num < 0 || rate_den <= 0 || burst < 0 {
            return Err(FixtureError::Parse(format!(
                "invalid host `{alias}` rate/burst ({rate_num}/{rate_den}, burst {burst})"
            )));
        }
        let b = ReferenceTokenBucket::new(
            i128::from(rate_num),
            i128::from(rate_den),
            i128::from(burst),
        );
        let cap = j_i64(hm, "daily_cap")?;
        buckets.insert(alias, (b, cap));
    }

    let Some(JsonValue::Array(events)) = root.get("events") else {
        return Err(FixtureError::MissingField("events".into()));
    };
    let Some(JsonValue::Array(requests)) = root.get("requests") else {
        return Err(FixtureError::MissingField("requests".into()));
    };
    let traj_lines: Vec<&str> = traj_text.lines().filter(|l| !l.trim().is_empty()).collect();
    if traj_lines.len() != requests.len() {
        return Err(FixtureError::ReplayMismatch(format!(
            "trajectory len {} != requests len {}",
            traj_lines.len(),
            requests.len()
        )));
    }

    let mut ev_idx = 0usize;
    let mut archive_approved = false;
    let mut cooldown_until: BTreeMap<String, i64> = BTreeMap::new();
    let mut daily_counts: BTreeMap<(String, i64), i64> = BTreeMap::new();
    let mut admitted = 0usize;
    let mut refused = 0usize;
    let mut over_budget = 0usize;
    let mut coverage_advances = 0usize;

    for (step, (req_v, exp_line)) in requests.iter().zip(traj_lines.iter()).enumerate() {
        let rm = j_obj(req_v, "request")?;
        let t = j_i64(rm, "at_ms")?;
        while ev_idx < events.len() {
            let em = j_obj(&events[ev_idx], "event")?;
            if j_i64(em, "at_ms")? > t {
                break;
            }
            match j_str(em, "kind")? {
                "scoped_approval_grant" => archive_approved = true,
                "revocation_fence" => archive_approved = false,
                "retry_after" => {
                    let h = j_str(em, "host")?.to_owned();
                    let until = j_i64(em, "at_ms")? + j_i64(em, "seconds")? * 1000;
                    let entry = cooldown_until.entry(h).or_insert(0);
                    *entry = (*entry).max(until);
                }
                _ => {}
            }
            ev_idx += 1;
        }

        let host = j_str(rm, "host")?;
        let path = j_str(rm, "path")?;
        let day = j_i64(rm, "day")?;
        let status = j_i64(rm, "response_status")?;
        let (bucket, daily_cap) = buckets
            .get_mut(host)
            .ok_or_else(|| FixtureError::ReplayMismatch(format!("unknown host `{host}`")))?;
        let tok_before = bucket.refill_to(t);
        let day_key = (host.to_owned(), day);
        let used_today = *daily_counts.get(&day_key).unwrap_or(&0);
        let cd = *cooldown_until.get(host).unwrap_or(&0);

        let (decision, tok_after, cov_adv) = if host == "ebb-onehost.fixture"
            && path == "/oac"
            && !archive_approved
        {
            refused += 1;
            ("refused_archive_off", tok_before, false)
        } else if t < cd {
            refused += 1;
            ("deferred_cooldown", tok_before, false)
        } else if used_today >= *daily_cap {
            over_budget += 1;
            ("refused_daily_cap", tok_before, false)
        } else {
            let (ok, b, a) = bucket.try_take(t);
            debug_assert_eq!(b, tok_before);
            if ok {
                daily_counts.insert(day_key.clone(), used_today + 1);
                admitted += 1;
                let ca = status == 200;
                if ca {
                    coverage_advances += 1;
                }
                ("admitted", a, ca)
            } else {
                over_budget += 1;
                ("refused_over_budget", a, false)
            }
        };

        let exp_v = json::parse(exp_line.as_bytes())
            .map_err(|e| FixtureError::Parse(format!("parse trajectory line {step}: {e}")))?;
        let em = j_obj(&exp_v, "trajectory")?;
        let daily_after = *daily_counts.get(&day_key).unwrap_or(&0);
        if j_str(em, "decision")? != decision
            || i128::from(j_i64(em, "tokens_before_num")?) != tok_before.num
            || i128::from(j_i64(em, "tokens_before_den")?) != tok_before.den
            || i128::from(j_i64(em, "tokens_after_num")?) != tok_after.num
            || i128::from(j_i64(em, "tokens_after_den")?) != tok_after.den
            || j_i64(em, "daily_used_after")? != daily_after
            || em.get("coverage_advanced") != Some(&JsonValue::Bool(cov_adv))
        {
            return Err(FixtureError::ReplayMismatch(format!(
                "step {step} disagreed with expected_trajectory.ndjson (decision={decision})"
            )));
        }
    }

    Ok(Replay30dResult {
        total_requests: requests.len(),
        admitted,
        refused_policy_or_cooldown: refused,
        over_budget,
        coverage_advances,
    })
}

// ============================================================================
// BD-232 `fpline.capturelog/1` Bootstrap Fixture Verifier
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootstrapVerifyReport {
    pub entries: usize,
    pub last_line_sha256: Option<String>,
    pub final_budget_after: Option<u64>,
    pub final_cooldown_until: Option<String>,
}

pub fn verify_bootstrap_log(
    log_path: &Path,
    objects_dir: &Path,
) -> Result<BootstrapVerifyReport, FixtureError> {
    let raw = fs::read_to_string(log_path)
        .map_err(|e| FixtureError::Io(format!("read {}: {e}", log_path.display())))?;
    let line_count = raw.lines().count() as u64;
    if !raw.is_empty() && !raw.ends_with('\n') {
        return Err(FixtureError::BootstrapVerify {
            seq: line_count.saturating_sub(1),
            code: "capturelog_truncated",
            detail: "incomplete final record (missing trailing newline)".into(),
        });
    }

    let mut expected_prev: Option<String> = None;
    let mut client_version_digests: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut final_budget = None;
    let mut final_cooldown = None;
    let mut count = 0usize;

    for (idx, line) in raw.lines().enumerate() {
        let seq = idx as u64;
        let parsed = json::parse(line.as_bytes()).map_err(|e| FixtureError::BootstrapVerify {
            seq,
            code: "capturelog_corrupt",
            detail: format!("invalid JSON: {e}"),
        })?;
        let obj = j_obj(&parsed, "capturelog").map_err(|_| FixtureError::BootstrapVerify {
            seq,
            code: "capturelog_corrupt",
            detail: "line is not JSON object".into(),
        })?;
        if obj.get("schema").and_then(JsonValue::as_str) != Some("fpline.capturelog/1") {
            return Err(FixtureError::BootstrapVerify {
                seq,
                code: "capturelog_corrupt",
                detail: "unexpected schema".into(),
            });
        }
        let rec_seq = match obj.get("seq") {
            Some(JsonValue::Number(s)) => s.parse::<u64>().unwrap_or(u64::MAX),
            _ => u64::MAX,
        };
        if rec_seq != seq {
            return Err(FixtureError::BootstrapVerify {
                seq,
                code: "capturelog_seq_mismatch",
                detail: format!("expected seq {seq}, found {rec_seq}"),
            });
        }
        let prev = match obj.get("prev") {
            Some(JsonValue::Null) => None,
            Some(JsonValue::String(s)) => Some(s.clone()),
            _ => {
                return Err(FixtureError::BootstrapVerify {
                    seq,
                    code: "capturelog_corrupt",
                    detail: "invalid prev".into(),
                });
            }
        };
        if prev != expected_prev {
            return Err(FixtureError::BootstrapVerify {
                seq,
                code: "capturelog_chain_broken",
                detail: format!("expected prev {expected_prev:?}, found {prev:?}"),
            });
        }
        let url = obj.get("url").and_then(JsonValue::as_str).unwrap_or("");
        if check_loopback_url_or_path(url).is_err() {
            return Err(FixtureError::BootstrapVerify {
                seq,
                code: "non_loopback_url",
                detail: format!("fixture url `{url}` is not 127.0.0.1"),
            });
        }
        // PR2 client binary digest & invocation-profile digest checks
        let Some(JsonValue::Object(client)) = obj.get("client") else {
            return Err(FixtureError::BootstrapVerify {
                seq,
                code: "capturelog_corrupt",
                detail: "missing client object".into(),
            });
        };
        let cver = client.get("version").and_then(JsonValue::as_str).unwrap_or("").to_owned();
        let cs256 = client
            .get("executable_sha256")
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_owned();
        let cb3 = client
            .get("executable_blake3")
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_owned();
        let prof_s256 = client
            .get("profile_sha256")
            .and_then(JsonValue::as_str)
            .unwrap_or("");
        if prof_s256.trim().is_empty() || !prof_s256.starts_with("sha256:") {
            return Err(FixtureError::BootstrapVerify {
                seq,
                code: "missing_invocation_profile_digest",
                detail: "client.profile_sha256 missing or malformed".into(),
            });
        }
        if let Some((prev_s256, prev_b3)) = client_version_digests.get(&cver) {
            if prev_s256 != &cs256 || prev_b3 != &cb3 {
                return Err(FixtureError::BootstrapVerify {
                    seq,
                    code: "client_binary_digest_mismatch",
                    detail: format!(
                        "client version `{cver}` changed executable digest from ({prev_s256}, {prev_b3}) to ({cs256}, {cb3})"
                    ),
                });
            }
        } else {
            client_version_digests.insert(cver, (cs256, cb3));
        }

        // Verify stored object SHA-256 when sha256 is recorded (refuse malformed or path-traversal values)
        match obj.get("sha256") {
            None | Some(JsonValue::Null) => {}
            Some(JsonValue::String(obj_sha)) => {
                let Some(hex_only) = obj_sha.strip_prefix("sha256:") else {
                    return Err(FixtureError::BootstrapVerify {
                        seq,
                        code: "capturelog_corrupt",
                        detail: format!("malformed sha256 prefix `{obj_sha}`"),
                    });
                };
                if hex_only.len() != 64 || !hex_only.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err(FixtureError::BootstrapVerify {
                        seq,
                        code: "capturelog_corrupt",
                        detail: format!("invalid sha256 digest `{obj_sha}`"),
                    });
                }
                let obj_path = objects_dir.join(format!("{hex_only}.bin"));
                let mut buf = Vec::new();
                File::open(&obj_path)
                    .and_then(|mut f| f.read_to_end(&mut buf))
                    .map_err(|e| FixtureError::BootstrapVerify {
                        seq,
                        code: "object_missing",
                        detail: format!("open {}: {e}", obj_path.display()),
                    })?;
                let actual = sha256_prefixed(&buf);
                if actual != *obj_sha {
                    return Err(FixtureError::BootstrapVerify {
                        seq,
                        code: "object_sha256_mismatch",
                        detail: format!("expected {obj_sha}, got {actual}"),
                    });
                }
            }
            Some(_) => {
                return Err(FixtureError::BootstrapVerify {
                    seq,
                    code: "capturelog_corrupt",
                    detail: "sha256 field must be string or null".into(),
                });
            }
        }

        final_budget = obj
            .get("budget_after")
            .and_then(|v| match v {
                JsonValue::Number(s) => s.parse::<u64>().ok(),
                _ => None,
            });
        final_cooldown = obj
            .get("cooldown_until")
            .and_then(JsonValue::as_str)
            .map(str::to_owned);
        expected_prev = Some(sha256_prefixed(line.as_bytes()));
        count += 1;
    }

    Ok(BootstrapVerifyReport {
        entries: count,
        last_line_sha256: expected_prev,
        final_budget_after: final_budget,
        final_cooldown_until: final_cooldown,
    })
}

// ============================================================================
// Pack Manifest & FMT-ORACLE-1 Capture-Record Digest Verification
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackDigestSummary {
    pub scenarios_verified: usize,
    pub bootstrap_verified: usize,
    pub pending_independent_review: usize,
}

pub fn verify_capture_file_digest(
    repo_root: &Path,
    capture_json_path: &Path,
) -> Result<bool, FixtureError> {
    let raw = fs::read(capture_json_path)
        .map_err(|e| FixtureError::Io(format!("read {}: {e}", capture_json_path.display())))?;
    let v = json::parse(&raw)
        .map_err(|e| FixtureError::Parse(format!("parse {}: {e}", capture_json_path.display())))?;
    let m = j_obj(&v, "capture")?;
    if j_str(m, "schema")? != "FMT-ORACLE-1" {
        return Err(FixtureError::Parse("capture record schema must be FMT-ORACLE-1".into()));
    }
    let rel = j_str(m, "target_path")?;
    let rel_path = Path::new(rel);
    if rel_path.is_absolute()
        || rel_path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(FixtureError::Parse(format!(
            "refusing absolute or parent-traversal target_path `{rel}`"
        )));
    }
    let exp_b3 = j_str(m, "inputs_digest")?;
    let exp_s256 = j_str(m, "sha256")?;
    let target_bytes = fs::read(repo_root.join(rel_path))
        .map_err(|e| FixtureError::Io(format!("read target {rel}: {e}")))?;
    let obs_b3 = blake3_prefixed(&target_bytes);
    let obs_s256 = sha256_prefixed(&target_bytes);
    if obs_b3 != exp_b3 {
        return Err(FixtureError::DigestMismatch {
            path: rel.to_owned(),
            expected: exp_b3.to_owned(),
            observed: obs_b3,
        });
    }
    if obs_s256 != exp_s256 {
        return Err(FixtureError::DigestMismatch {
            path: rel.to_owned(),
            expected: exp_s256.to_owned(),
            observed: obs_s256,
        });
    }
    if let Some(cap_dir) = capture_json_path.parent() {
        if let Some(JsonValue::String(exp_seed)) = m.get("seed_blake3") {
            let seed_bytes = fs::read(cap_dir.join("seed.toml"))
                .map_err(|e| FixtureError::Io(format!("read seed.toml: {e}")))?;
            let obs_seed = blake3_prefixed(&seed_bytes);
            if obs_seed != *exp_seed {
                return Err(FixtureError::DigestMismatch {
                    path: cap_dir.join("seed.toml").display().to_string(),
                    expected: exp_seed.clone(),
                    observed: obs_seed,
                });
            }
        }
        if let Some(JsonValue::String(exp_tb3)) = m.get("trajectory_blake3") {
            let traj_bytes = fs::read(cap_dir.join("expected_trajectory.ndjson"))
                .map_err(|e| FixtureError::Io(format!("read expected_trajectory.ndjson: {e}")))?;
            let obs_tb3 = blake3_prefixed(&traj_bytes);
            if obs_tb3 != *exp_tb3 {
                return Err(FixtureError::DigestMismatch {
                    path: cap_dir.join("expected_trajectory.ndjson").display().to_string(),
                    expected: exp_tb3.clone(),
                    observed: obs_tb3,
                });
            }
            if let Some(JsonValue::String(exp_ts256)) = m.get("trajectory_sha256") {
                let obs_ts256 = sha256_prefixed(&traj_bytes);
                if obs_ts256 != *exp_ts256 {
                    return Err(FixtureError::DigestMismatch {
                        path: cap_dir.join("expected_trajectory.ndjson").display().to_string(),
                        expected: exp_ts256.clone(),
                        observed: obs_ts256,
                    });
                }
            }
        }
    }
    let pending = j_str(m, "review_status")? == "pending_independent_review";
    Ok(pending)
}

pub fn verify_fixture_pack_digests(repo_root: &Path) -> Result<PackDigestSummary, FixtureError> {
    let pack_root = repo_root.join("data/fixtures/harvest");
    let raw = fs::read(pack_root.join("manifest.json"))
        .map_err(|e| FixtureError::Io(format!("read harvest manifest.json: {e}")))?;
    let v = json::parse(&raw)
        .map_err(|e| FixtureError::Parse(format!("parse harvest manifest.json: {e}")))?;
    let root = j_obj(&v, "manifest")?;

    let mut pending = 0usize;
    let Some(JsonValue::Array(scenarios)) = root.get("scenarios") else {
        return Err(FixtureError::MissingField("scenarios".into()));
    };
    for s in scenarios {
        let sm = j_obj(s, "scenario")?;
        let cap_rel = j_str(sm, "capture_path")?;
        if verify_capture_file_digest(repo_root, &pack_root.join(cap_rel))? {
            pending += 1;
        }
    }
    let replay = j_obj(
        root.get("replay_30d")
            .ok_or_else(|| FixtureError::MissingField("replay_30d".into()))?,
        "replay_30d",
    )?;
    if verify_capture_file_digest(repo_root, &pack_root.join(j_str(replay, "capture_path")?))? {
        pending += 1;
    }
    let boot = j_obj(
        root.get("bootstrap")
            .ok_or_else(|| FixtureError::MissingField("bootstrap".into()))?,
        "bootstrap",
    )?;
    let Some(JsonValue::Array(bfixtures)) = boot.get("fixtures") else {
        return Err(FixtureError::MissingField("bootstrap.fixtures".into()));
    };
    for bf in bfixtures {
        let bm = j_obj(bf, "bootstrap fixture")?;
        if verify_capture_file_digest(repo_root, &pack_root.join(j_str(bm, "capture_path")?))? {
            pending += 1;
        }
    }
    Ok(PackDigestSummary {
        scenarios_verified: scenarios.len(),
        bootstrap_verified: bfixtures.len(),
        pending_independent_review: pending,
    })
}
