//! Governed `fplined --role harvester` execution engine (`BD-953`, `§44.5`, `OPEN-SUB-12`).
//!
//! `ProcessRole::Harvester` is the sole process role permitted to perform outbound HTTP/HTTPS
//! fetches. It enforces `fpline-harvest::governor::Governor` write-ahead budget persistence,
//! `OPEN-EBB-HARVEST` and `OPEN-DATA-KEY` default walls, 90-day terms freshness, robots disallow,
//! no-redirect / `Accept-Encoding: identity` / byte-cap transport rules, CAS `RawObject` storage,
//! and immutable `HarvestRun` receipts in `ContextId::CellSrc`.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use fpline_core::Digest;
use fpline_core::hash::{hash, sha256_bytes};
use fpline_envelope::{JsonValue, json};
use fpline_harvest::TERMS_REVIEW_SECONDS;
use fpline_harvest::governor::{
    BudgetRequest, Governor, GovernorConfig, GovernorError, HostClass, HostConfig,
    TransportOutcome,
};
use fpline_ledger::{ContextId, DeltaRecord, HeadWitness, LedgerStore};
use fpline_object::{CasStore, RawProvenance};
use fpline_runtime::storage::{
    DurabilityClass, DurableFs, IntegrityCheck, OsDurableFs, publish_durable_with_fs,
};
use fpline_time::{Instant, TimeEvidence, TimeSource};

pub const DEFAULT_MAX_HARVEST_BYTES: usize = 16 * 1024 * 1024;
pub const DEFAULT_HARVESTER_UA: &str = "franken-pipelines-harvester/0.1 (+public-data-lane)";

/// Runtime configuration for `HarvesterEngine`.
#[derive(Clone, Debug)]
pub struct HarvesterConfig {
    pub data_dir: PathBuf,
    pub allow_loopback: bool,
    pub allow_ebb: bool,
    pub allow_keyed: bool,
    pub outbox_mode: bool,
    pub max_bytes: usize,
    pub user_agent: String,
    pub curl_bin: PathBuf,
}

impl HarvesterConfig {
    #[must_use]
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            data_dir,
            allow_loopback: false,
            allow_ebb: false,
            allow_keyed: false,
            outbox_mode: false,
            max_bytes: DEFAULT_MAX_HARVEST_BYTES,
            user_agent: DEFAULT_HARVESTER_UA.to_owned(),
            curl_bin: PathBuf::from("/usr/bin/curl"),
        }
    }
}

/// One planned source fetch item admitted by the harvester pre-flight checks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HarvestWorkItem {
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

/// Raw HTTP response returned by a non-redirecting, non-decompressing transport.
#[derive(Clone, Debug)]
pub struct TransportResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub transfer_complete: bool,
}

/// Pluggable transport boundary (loopback HTTP for deterministic tests; pinned curl for HTTPS).
pub trait HarvestTransport {
    fn get(
        &self,
        endpoint: &str,
        user_agent: &str,
        max_bytes: usize,
    ) -> Result<TransportResponse, String>;
}

/// Outcome recorded for one work item during a harvest run.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HarvestItemOutcome {
    Stored {
        request_id: String,
        source_key: String,
        endpoint: String,
        cas_root: String,
        raw_sha256: String,
        bytes: u64,
        cell_src_seq: u64,
        receipt_digest: String,
    },
    AlreadyCompleted {
        request_id: String,
        source_key: String,
    },
    Refused {
        request_id: String,
        source_key: String,
        code: u16,
        title: String,
        detail: String,
        network_attempted: bool,
    },
    HttpError {
        request_id: String,
        source_key: String,
        status: u16,
        consecutive_failures: u32,
        paused: bool,
    },
    TransportError {
        request_id: String,
        source_key: String,
        detail: String,
        consecutive_failures: u32,
        paused: bool,
    },
}

impl HarvestItemOutcome {
    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        let mut m = BTreeMap::new();
        match self {
            Self::Stored {
                request_id,
                source_key,
                endpoint,
                cas_root,
                raw_sha256,
                bytes,
                cell_src_seq,
                receipt_digest,
            } => {
                m.insert("status".into(), JsonValue::string("stored"));
                m.insert("request_id".into(), JsonValue::string(request_id));
                m.insert("source_key".into(), JsonValue::string(source_key));
                m.insert("endpoint".into(), JsonValue::string(endpoint));
                m.insert("cas_root".into(), JsonValue::string(cas_root));
                m.insert("raw_sha256".into(), JsonValue::string(raw_sha256));
                m.insert("bytes".into(), JsonValue::unsigned(*bytes));
                m.insert("cell_src_seq".into(), JsonValue::unsigned(*cell_src_seq));
                m.insert("receipt_digest".into(), JsonValue::string(receipt_digest));
                m.insert("network_attempted".into(), JsonValue::Bool(true));
            }
            Self::AlreadyCompleted {
                request_id,
                source_key,
            } => {
                m.insert("status".into(), JsonValue::string("already_completed"));
                m.insert("request_id".into(), JsonValue::string(request_id));
                m.insert("source_key".into(), JsonValue::string(source_key));
                m.insert("network_attempted".into(), JsonValue::Bool(false));
            }
            Self::Refused {
                request_id,
                source_key,
                code,
                title,
                detail,
                network_attempted,
            } => {
                m.insert("status".into(), JsonValue::string("refused"));
                m.insert("request_id".into(), JsonValue::string(request_id));
                m.insert("source_key".into(), JsonValue::string(source_key));
                m.insert("refusal_code".into(), JsonValue::unsigned(u64::from(*code)));
                m.insert("title".into(), JsonValue::string(title));
                m.insert("detail".into(), JsonValue::string(detail));
                m.insert("network_attempted".into(), JsonValue::Bool(*network_attempted));
            }
            Self::HttpError {
                request_id,
                source_key,
                status,
                consecutive_failures,
                paused,
            } => {
                m.insert("status".into(), JsonValue::string("http_error"));
                m.insert("request_id".into(), JsonValue::string(request_id));
                m.insert("source_key".into(), JsonValue::string(source_key));
                m.insert("http_status".into(), JsonValue::unsigned(u64::from(*status)));
                m.insert("consecutive_failures".into(), JsonValue::unsigned(u64::from(*consecutive_failures)),);
                m.insert("paused".into(), JsonValue::Bool(*paused));
                m.insert("network_attempted".into(), JsonValue::Bool(true));
            }
            Self::TransportError {
                request_id,
                source_key,
                detail,
                consecutive_failures,
                paused,
            } => {
                m.insert("status".into(), JsonValue::string("transport_error"));
                m.insert("request_id".into(), JsonValue::string(request_id));
                m.insert("source_key".into(), JsonValue::string(source_key));
                m.insert("detail".into(), JsonValue::string(detail));
                m.insert("consecutive_failures".into(), JsonValue::unsigned(u64::from(*consecutive_failures)),);
                m.insert("paused".into(), JsonValue::Bool(*paused));
                m.insert("network_attempted".into(), JsonValue::Bool(true));
            }
        }
        JsonValue::Object(m)
    }
}

/// Summary emitted after executing a batch of planned harvest items.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HarvestRunReport {
    pub items: Vec<HarvestItemOutcome>,
    pub stored_count: usize,
    pub refused_count: usize,
    pub error_count: usize,
    pub already_completed_count: usize,
    pub governor_checkpoint_digest: String,
}

impl HarvestRunReport {
    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(BTreeMap::from([
            (
                "items".into(),
                JsonValue::Array(self.items.iter().map(HarvestItemOutcome::to_json).collect()),
            ),
            (
                "stored_count".into(),
                JsonValue::unsigned(self.stored_count as u64),
            ),
            (
                "refused_count".into(),
                JsonValue::unsigned(self.refused_count as u64),
            ),
            (
                "error_count".into(),
                JsonValue::unsigned(self.error_count as u64),
            ),
            (
                "already_completed_count".into(),
                JsonValue::unsigned(self.already_completed_count as u64),
            ),
            (
                "governor_checkpoint_digest".into(),
                JsonValue::string(&self.governor_checkpoint_digest),
            ),
        ]))
    }
}

/// Pure-Rust HTTP/1.1 loopback transport restricted strictly to `127.0.0.1` / `localhost`.
/// Never follows redirects and always sends `Accept-Encoding: identity`.
pub struct LoopbackHttpTransport;

impl HarvestTransport for LoopbackHttpTransport {
    fn get(&self, endpoint: &str, user_agent: &str, max_bytes: usize) -> Result<TransportResponse, String> {
        if user_agent.bytes().any(|b| b == b'\r' || b == b'\n' || b < 0x20 || b == 0x7f) { return Err("invalid control character in user_agent".into()); }
        let (scheme, host, port, path_query) = parse_endpoint_parts(endpoint)?;
        if scheme != "http" || (host != "127.0.0.1" && host != "localhost") {
            return Err(format!(
                "loopback transport only permits http://127.0.0.1 or http://localhost, got {endpoint}"
            ));
        }
        let port = port.unwrap_or(80);
        let addr: SocketAddr = format!("127.0.0.1:{port}")
            .parse()
            .map_err(|e| format!("invalid loopback address: {e}"))?;
        let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(5))
            .map_err(|e| format!("connect {addr}: {e}"))?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

        let req = format!(
            "GET {path_query} HTTP/1.1\r\nHost: {host}:{port}\r\nUser-Agent: {user_agent}\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n"
        );
        stream
            .write_all(req.as_bytes())
            .map_err(|e| format!("write request: {e}"))?;
        stream.flush().map_err(|e| format!("flush request: {e}"))?;

        let cap = max_bytes.saturating_add(65_536);
        let mut raw = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            let n = stream.read(&mut buf).map_err(|e| format!("read response: {e}"))?;
            if n == 0 { break; }
            if raw.len().saturating_add(n) > cap {
                return Err(format!("response exceeded {max_bytes} byte limit"));
            }
            raw.extend_from_slice(&buf[..n]);
        }
        parse_http_response(&raw, max_bytes)
    }
}

/// Production HTTPS transport backed by pinned `/usr/bin/curl` (zero extra Rust HTTP crates).
/// Enforces `--max-redirs 0`, `--proto =https`, `Accept-Encoding: identity`, and byte limits.
pub struct PinnedCurlTransport {
    pub curl_bin: PathBuf,
}

impl HarvestTransport for PinnedCurlTransport {
    fn get(&self, endpoint: &str, user_agent: &str, max_bytes: usize) -> Result<TransportResponse, String> {
        if user_agent.bytes().any(|b| b == b'\r' || b == b'\n' || b < 0x20 || b == 0x7f) { return Err("invalid control character in user_agent".into()); }
        let (scheme, host, port, path_query) = parse_endpoint_parts(endpoint)?;
        if scheme != "https" {
            return Err(format!(
                "pinned curl transport requires https:// endpoint, got {endpoint}"
            ));
        }
        let canon_url = crate::daemon::format_http_endpoint(&scheme, &host, port, &path_query);
        if !fs::metadata(&self.curl_bin).is_ok_and(|m| m.file_type().is_file()) {
            return Err(format!("pinned curl binary not found at {}", self.curl_bin.display()));
        }
        let mut child = Command::new(&self.curl_bin)
            .args([
                "-q", "--globoff", "--no-netrc", "--silent", "--show-error", "--include", "--raw",
                "--max-redirs", "0", "--proto", "=https", "--proto-redir", "=https",
                "--connect-timeout", "10", "--max-time", "30",
                "--max-filesize", &max_bytes.to_string(),
                "-H", "Accept-Encoding: identity",
                "-H", &format!("User-Agent: {user_agent}"),
                "--", &canon_url,
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("spawn curl: {e}"))?;
        let stderr_pipe = child.stderr.take();
        let stderr_thr = std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(s) = stderr_pipe { let _ = s.take(8192).read_to_end(&mut buf); }
            buf
        });
        let stdout_cap = max_bytes.saturating_add(64 * 1024);
        let mut stdout = Vec::new();
        let read_res = if let Some(out_pipe) = child.stdout.take() {
            out_pipe.take((stdout_cap as u64).saturating_add(1)).read_to_end(&mut stdout).map(|_| ())
        } else {
            Ok(())
        };
        if read_res.is_err() || stdout.len() > stdout_cap {
            let _ = child.kill();
            let _ = child.wait();
            let _ = stderr_thr.join();
            return match read_res {
                Err(e) => Err(format!("read curl stdout: {e}")),
                Ok(()) => Err(format!("curl HTTP response exceeded {stdout_cap}-byte cap")),
            };
        }
        let status = match child.wait() {
            Ok(s) => s,
            Err(e) => {
                let _ = stderr_thr.join();
                return Err(format!("wait curl: {e}"));
            }
        };
        let stderr_buf = stderr_thr.join().unwrap_or_default();
        if !status.success() {
            let err = String::from_utf8_lossy(&stderr_buf).trim().to_owned();
            return Err(format!("curl exited {status}: {err}"));
        }
        parse_http_response(&stdout, max_bytes)
    }
}

/// Combined transport choosing loopback HTTP (only when explicitly enabled) or pinned HTTPS curl.
pub struct DefaultHarvesterTransport {
    pub allow_loopback: bool,
    pub curl_bin: PathBuf,
}

impl HarvestTransport for DefaultHarvesterTransport {
    fn get(&self, endpoint: &str, user_agent: &str, max_bytes: usize) -> Result<TransportResponse, String> {
        let (scheme, host, _, _) = parse_endpoint_parts(endpoint)?;
        if scheme == "http" {
            if !self.allow_loopback || (host != "127.0.0.1" && host != "localhost") {
                return Err(format!(
                    "non-HTTPS endpoint '{endpoint}' refused (loopback requires explicit --loopback-allow)"
                ));
            }
            LoopbackHttpTransport.get(endpoint, user_agent, max_bytes)
        } else {
            PinnedCurlTransport {
                curl_bin: self.curl_bin.clone(),
            }
            .get(endpoint, user_agent, max_bytes)
        }
    }
}

/// Stateful governed harvester integrating `CasStore`, `LedgerStore` (`CELL-SRC`, or
/// lock-free durable outbox dropbox when `outbox_mode == true` for concurrent daemon execution),
/// and `Governor`.
pub struct HarvesterEngine {
    config: HarvesterConfig,
    cas: CasStore,
    ledger: Option<LedgerStore>,
    governor: Governor,
    stack_lock_digest: Digest,
}

impl HarvesterEngine {
    /// Open `CasStore`, optional `LedgerStore`, and restore or initialize persistent `Governor` state.
    pub fn open(config: HarvesterConfig, hosts: Vec<HostConfig>, now_unix: i64) -> Result<Self, String> {
        let harv_dir = crate::daemon::ensure_harvester_dir(&config.data_dir, None, true)?
            .ok_or_else(|| "missing harvester dir".to_owned())?;
        let cas = CasStore::open(config.data_dir.join("cas")).map_err(|e| format!("open cas: {e}"))?;
        let ledger = if config.outbox_mode {
            let _ = crate::daemon::ensure_harvester_dir(&config.data_dir, Some("outbox"), true)?;
            None
        } else {
            Some(LedgerStore::open(config.data_dir.join("ledger"), "local-posix-fs")
                .map_err(|e| format!("open ledger: {e}"))?)
        };
        let gov_cfg = GovernorConfig::new(hosts, hash(b"fpline.harvester.governor.seed.v1"))
            .map_err(|e| format!("governor config: {e}"))?;
        let chk_path = harv_dir.join("governor.chk");
        let governor = if !matches!(fs::symlink_metadata(&chk_path), Err(ref e) if e.kind() == std::io::ErrorKind::NotFound) {
            let bytes = fpline_runtime::storage::DurableFs::read_bytes(&OsDurableFs::new(), &chk_path)
                .map_err(|e| format!("read governor checkpoint: {e}"))?;
            Governor::restore(gov_cfg, &bytes).map_err(|e| format!("restore governor checkpoint: {e}"))?
        } else {
            Governor::new(gov_cfg, Instant::from_unix_seconds(now_unix))
        };
        let mut engine = Self {
            config,
            cas,
            ledger,
            governor,
            stack_lock_digest: hash(include_bytes!("../../../franken-stack.lock")),
        };
        engine.persist_governor_checkpoint()?;
        Ok(engine)
    }

    #[must_use]
    pub fn governor(&self) -> &Governor {
        &self.governor
    }

    #[must_use]
    pub fn cas(&self) -> &CasStore {
        &self.cas
    }

    #[must_use]
    pub fn ledger(&self) -> Option<&LedgerStore> {
        self.ledger.as_ref()
    }

    fn persist_governor_checkpoint_raw(&self) -> Result<Digest, fpline_runtime::storage::PersistFault> {
        let bytes = self
            .governor
            .checkpoint()
            .map_err(|e| fpline_runtime::storage::PersistFault::VerificationFailed { detail: format!("encode governor checkpoint: {e}") })?;
        let digest = hash(&bytes);
        let harv_dir = crate::daemon::ensure_harvester_dir(&self.config.data_dir, None, true)
            .map_err(|detail| fpline_runtime::storage::PersistFault::VerificationFailed { detail })?
            .ok_or_else(|| fpline_runtime::storage::PersistFault::VerificationFailed { detail: "missing harvester dir".into() })?;
        let mut fs_impl = OsDurableFs::default();
        publish_durable_with_fs(&mut fs_impl, &harv_dir, "governor.chk", &bytes, IntegrityCheck::Blake3(digest), DurabilityClass::Checkpoint, false)?;
        Ok(digest)
    }

    fn persist_governor_checkpoint(&mut self) -> Result<Digest, String> {
        self.persist_governor_checkpoint_raw().map_err(|e| format!("persist governor checkpoint: {e}"))
    }

    /// Execute one batch of planned work items strictly under admission, terms, robots, and governor walls.
    pub fn execute_batch<T: HarvestTransport>(&mut self, items: &[HarvestWorkItem], transport: &T, now_unix: i64) -> Result<HarvestRunReport, String> {
        let now = Instant::from_unix_seconds(now_unix);
        let mut outcomes = Vec::with_capacity(items.len());
        let mut stored_count = 0usize;
        let mut refused_count = 0usize;
        let mut error_count = 0usize;
        let mut already_completed_count = 0usize;

        for item in items {
            let outcome = self.execute_item(item, transport, now)?;
            match &outcome {
                HarvestItemOutcome::Stored { .. } => stored_count += 1,
                HarvestItemOutcome::AlreadyCompleted { .. } => already_completed_count += 1,
                HarvestItemOutcome::Refused { .. } => refused_count += 1,
                HarvestItemOutcome::HttpError { .. } | HarvestItemOutcome::TransportError { .. } => {
                    error_count += 1;
                }
            }
            outcomes.push(outcome);
        }

        let chk_digest = self.persist_governor_checkpoint()?;
        Ok(HarvestRunReport {
            items: outcomes,
            stored_count,
            refused_count,
            error_count,
            already_completed_count,
            governor_checkpoint_digest: chk_digest.to_hex(),
        })
    }

    fn execute_item<T: HarvestTransport>(&mut self, item: &HarvestWorkItem, transport: &T, now: Instant) -> Result<HarvestItemOutcome, String> {
        let valid_tok = |s: &str| !s.is_empty() && s == s.trim() && !s.bytes().any(|b| b < 0x20 || b == 0x7f);
        if !valid_tok(&item.request_id) || !valid_tok(&item.source_key) || !valid_tok(&item.feed) { return Err("harvest work item requires trimmed, control-free, non-empty request_id, source_key, and feed".into()); }
        // 1. OPEN-EBB-HARVEST default wall (zero network bytes, zero budget spent).
        if item.host_class == HostClass::Ebb && !self.config.allow_ebb {
            return Ok(HarvestItemOutcome::Refused {
                request_id: item.request_id.clone(),
                source_key: item.source_key.clone(),
                code: 340,
                title: "TermsUnresolved".into(),
                detail: "OPEN-EBB-HARVEST default forbids EBB collection or probing".into(),
                network_attempted: false,
            });
        }
        // 2. OPEN-DATA-KEY default wall (zero network bytes, zero budget spent).
        if item.requires_api_key && !self.config.allow_keyed {
            return Ok(HarvestItemOutcome::Refused {
                request_id: item.request_id.clone(),
                source_key: item.source_key.clone(),
                code: 340,
                title: "TermsUnresolved".into(),
                detail: "OPEN-DATA-KEY default permits keyless public sources only".into(),
                network_attempted: false,
            });
        }
        // 3. Terms resolution + 90-day review freshness check.
        let now_secs = now.unix_seconds();
        if !item.terms_resolved
            || item.terms_reviewed_at_unix > now_secs
            || now_secs.saturating_sub(item.terms_reviewed_at_unix) > TERMS_REVIEW_SECONDS
        {
            return Ok(HarvestItemOutcome::Refused {
                request_id: item.request_id.clone(),
                source_key: item.source_key.clone(),
                code: 340,
                title: "TermsUnresolved".into(),
                detail: "source terms are unresolved or older than 90 days".into(),
                network_attempted: false,
            });
        }
        // 4. Robots disallow check.
        if item.robots_disallowed {
            return Ok(HarvestItemOutcome::Refused {
                request_id: item.request_id.clone(),
                source_key: item.source_key.clone(),
                code: 341,
                title: "RobotsDisallowed".into(),
                detail: "robots.txt disallows automated harvest for this path".into(),
                network_attempted: false,
            });
        }
        // 5. Endpoint scheme & loopback gate.
        let (scheme, host, port, path_query) = match parse_endpoint_parts(&item.endpoint) {
            Ok(parts) => parts,
            Err(msg) => {
                return Ok(HarvestItemOutcome::Refused {
                    request_id: item.request_id.clone(),
                    source_key: item.source_key.clone(),
                    code: 342,
                    title: "InvalidEndpoint".into(),
                    detail: msg,
                    network_attempted: false,
                });
            }
        };
        let canon_ep = crate::daemon::format_http_endpoint(&scheme, &host, port, &path_query);
        if scheme == "http" && (!self.config.allow_loopback || (host != "127.0.0.1" && host != "localhost")) {
            return Ok(HarvestItemOutcome::Refused {
                request_id: item.request_id.clone(),
                source_key: item.source_key.clone(),
                code: 342,
                title: "InsecureEndpoint".into(),
                detail: "http:// endpoints are forbidden outside explicit loopback test mode".into(),
                network_attempted: false,
            });
        }

        // 6. Unified idempotent completion guard across governor, CELL-SRC, outbox/, processed_outbox/,
        //    and per-request bindings/ (runs even when governor.chk is absent/reinitialized!).
        let req_digest = hash(format!("fpline.harvest.req.v1:{}", item.request_id).as_bytes());
        let gov_completed = self.governor.completed(req_digest);
        let same_binding = |v: &JsonValue| {
            v.get("endpoint").and_then(JsonValue::as_str).is_some_and(|ep| norm_ep(ep) == canon_ep)
                && v.get("source_key").and_then(JsonValue::as_str) == Some(item.source_key.as_str())
                && v.get("feed").and_then(JsonValue::as_str) == Some(item.feed.as_str())
        };
        let (mut matched, mut conflicting, mut first_scan_err) = (false, false, None::<String>);
        if let Some(ref l) = self.ledger {
            for d in l.batches_for(ContextId::CellSrc).into_iter().flat_map(|b| b.deltas.iter()).filter(|d| d.kind == "harvest.run") {
                match json::parse(&d.payload) {
                    Ok(v) => match v.get("request_id").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty()) {
                        Some(rid) if rid == item.request_id.as_str() => { if same_binding(&v) { matched = true; } else { conflicting = true; break; } }
                        Some(_) => {}
                        None if first_scan_err.is_none() => { first_scan_err = Some("missing request_id in CELL-SRC harvest.run delta".into()); }
                        None => {}
                    },
                    Err(e) if first_scan_err.is_none() => { first_scan_err = Some(format!("corrupt CELL-SRC harvest.run delta: {e}")); }
                    Err(_) => {}
                }
            }
        }
        if !conflicting {
            for sub in ["outbox", "processed_outbox"] {
                let dir = match crate::daemon::ensure_harvester_dir(&self.config.data_dir, Some(sub), false) {
                    Ok(Some(d)) => d,
                    Ok(None) => continue,
                    Err(e) => { if first_scan_err.is_none() { first_scan_err = Some(e); } continue; }
                };
                let entries = match fs::read_dir(&dir) {
                    Ok(e) => e,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                    Err(e) => { if first_scan_err.is_none() { first_scan_err = Some(format!("read harvester {sub}: {e}")); } continue; }
                };
                let mut json_paths = Vec::new();
                for entry in entries {
                    let p = match entry { Ok(e) => e.path(), Err(e) => { if first_scan_err.is_none() { first_scan_err = Some(format!("read {sub} entry: {e}")); } continue; } };
                    if p.extension().and_then(|e| e.to_str()) == Some("json") { json_paths.push(p); }
                }
                json_paths.sort();
                for p in json_paths {
                    let parsed = crate::daemon::read_bounded_regular_file(&p, json::MAX_BYTES).and_then(|raw| {
                        let env = json::parse(&raw).map_err(|e| format!("corrupt {sub} JSON {}: {e}", p.display()))?;
                        let ps = env.get("payload_json").and_then(JsonValue::as_str).ok_or_else(|| format!("missing payload_json in {}", p.display()))?;
                        let exp = env.get("payload_blake3").and_then(JsonValue::as_str).ok_or_else(|| format!("missing payload_blake3 in {}", p.display()))?;
                        if hash(ps.as_bytes()).to_hex() != exp { return Err(format!("corrupt payload_blake3 in {}", p.display())); }
                        json::parse(ps.as_bytes()).map_err(|e| format!("corrupt payload in {}: {e}", p.display()))
                    });
                    match parsed {
                        Ok(v) => match v.get("request_id").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty()) {
                            Some(rid) if rid == item.request_id.as_str() => { if same_binding(&v) { matched = true; } else { conflicting = true; break; } }
                            Some(_) => {}
                            None if first_scan_err.is_none() => { first_scan_err = Some(format!("missing request_id in {sub} {}", p.display())); }
                            None => {}
                        },
                        Err(e) if first_scan_err.is_none() => { first_scan_err = Some(e); }
                        Err(_) => {}
                    }
                }
                if conflicting { break; }
            }
        }
        if !conflicting {
            // Keyed strictly to item.request_id: fail closed even if another store matched.
            match Self::check_binding_file(&self.config.data_dir, req_digest, item, &canon_ep)? {
                Some(true) => { matched = true; }
                Some(false) => { conflicting = true; }
                None => {}
            }
        }
        if conflicting {
            return Ok(HarvestItemOutcome::Refused { request_id: item.request_id.clone(), source_key: item.source_key.clone(), code: 560, title: "KeyConflict".into(), detail: "request_id already committed for a different source_key, feed, or endpoint".into(), network_attempted: false });
        }
        if let Some(e) = first_scan_err { return Err(e); }
        if matched {
            return Ok(HarvestItemOutcome::AlreadyCompleted { request_id: item.request_id.clone(), source_key: item.source_key.clone() });
        }
        if gov_completed {
            return Ok(HarvestItemOutcome::Refused { request_id: item.request_id.clone(), source_key: item.source_key.clone(), code: 560, title: "KeyConflict".into(), detail: "request_id already consumed governor budget without a durable receipt; allocate a fresh request_id to retry".into(), network_attempted: false });
        }

        // 7. Spend governor budget AND checkpoint write-ahead BEFORE sending any network bytes.
        let binding = hash(
            format!(
                "fpline.harvest.bind.v1:{}:{}:{}",
                item.source_key, item.feed, canon_ep
            )
            .as_bytes(),
        );
        let budget_req = BudgetRequest {
            request_id: req_digest,
            binding,
            endpoint: canon_ep.clone(),
            feed: item.feed.clone(),
            pipeline_day: None,
        };
        let prev_governor = self.governor.clone();
        let reservation = match self.governor.reserve(budget_req, now) {
            Ok(r) => r,
            Err(err) => {
                let code = err.refusal_code().unwrap_or(345);
                return Ok(HarvestItemOutcome::Refused {
                    request_id: item.request_id.clone(),
                    source_key: item.source_key.clone(),
                    code,
                    title: match err {
                        GovernorError::HostBudgetExceeded { .. }
                        | GovernorError::PipelineBudgetExceeded { .. }
                        | GovernorError::FeedBusy => "HostBudgetExceeded".into(),
                        _ => "GovernorRefused".into(),
                    },
                    detail: err.to_string(),
                    network_attempted: false,
                });
            }
        };
        if let Err(fault) = self.persist_governor_checkpoint_raw() {
            if matches!(fault, fpline_runtime::storage::PersistFault::DirFlushFailed { .. } | fpline_runtime::storage::PersistFault::UnlinkFailed { .. }) {
                let _ = self.governor.complete(&reservation, TransportOutcome::Failure, None, now);
                let _ = self.persist_governor_checkpoint();
            } else {
                // Pre-rename failure: zero network I/O occurred and governor.chk was untouched; roll back cleanly.
                self.governor = prev_governor;
            }
            return Err(format!("persist governor checkpoint: {fault}"));
        }

        // 8. Dispatch bounded, non-redirecting HTTP GET.
        let resp = match transport.get(&canon_ep, &self.config.user_agent, self.config.max_bytes) {
            Ok(r) => r,
            Err(detail) => {
                let comp = self
                    .governor
                    .complete(&reservation, TransportOutcome::Failure, None, now)
                    .map_err(|e| format!("governor complete failure: {e}"))?;
                self.persist_governor_checkpoint()?;
                return Ok(HarvestItemOutcome::TransportError {
                    request_id: item.request_id.clone(),
                    source_key: item.source_key.clone(),
                    detail,
                    consecutive_failures: comp.consecutive_failures,
                    paused: comp.paused_until.is_some(),
                });
            }
        };

        let retry_after = resp
            .headers
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case("retry-after"))
            .filter_map(|(_, v)| fpline_harvest::governor::retry_after_deadline(v, now).ok().map(|d| (v.as_str(), d)))
            .max_by_key(|(_, d)| *d)
            .map(|(v, _)| v);

        // 9. Redirects are NEVER auto-followed; account them in governor and refuse cleanly.
        if matches!(resp.status, 301 | 302 | 303 | 307 | 308) {
            let _ = self
                .governor
                .complete(&reservation, TransportOutcome::Http(resp.status), retry_after, now)
                .map_err(|e| format!("governor complete redirect: {e}"))?;
            self.persist_governor_checkpoint()?;
            return Ok(HarvestItemOutcome::Refused {
                request_id: item.request_id.clone(),
                source_key: item.source_key.clone(),
                code: 342,
                title: "RedirectNotFollowed".into(),
                detail: format!("HTTP {} redirect refused without auto-following", resp.status),
                network_attempted: true,
            });
        }

        if !resp.transfer_complete || resp.body.len() > self.config.max_bytes {
            let comp = self
                .governor
                .complete(&reservation, TransportOutcome::Failure, retry_after, now)
                .map_err(|e| format!("governor complete incomplete: {e}"))?;
            self.persist_governor_checkpoint()?;
            return Ok(HarvestItemOutcome::TransportError {
                request_id: item.request_id.clone(),
                source_key: item.source_key.clone(),
                detail: "response transfer incomplete or exceeded max_bytes".into(),
                consecutive_failures: comp.consecutive_failures,
                paused: comp.paused_until.is_some(),
            });
        }

        if resp.status != 200 {
            let comp = self
                .governor
                .complete(&reservation, TransportOutcome::Http(resp.status), retry_after, now)
                .map_err(|e| format!("governor complete http error: {e}"))?;
            self.persist_governor_checkpoint()?;
            return Ok(HarvestItemOutcome::HttpError {
                request_id: item.request_id.clone(),
                source_key: item.source_key.clone(),
                status: resp.status,
                consecutive_failures: comp.consecutive_failures,
                paused: comp.paused_until.is_some(),
            });
        }

        // 10–11. Persist RawObject into CAS + CELL-SRC/outbox atomically; settle pending reservation
        //        preserving server Retry-After on EVERY error path so the feed never wedges (345).
        let persist_res = (|| -> Result<(fpline_object::cas::RawObjectReceipt, String, u64, String), String> {
            let provenance = RawProvenance { source_key: item.source_key.clone(), parser_id: "fplined-harvester".into(), parser_version: "0.1.0".into(), locator: canon_ep.clone(), retrieved_at_utc: format!("unix:{now_secs}") };
            let cas_receipt = self.cas.put_raw_object(&resp.body, provenance).map_err(|e| format!("cas put_raw_object: {e}"))?;
            let sha256_hex = crate::daemon::hex_bytes(&sha256_bytes(&resp.body));
            let payload_obj = JsonValue::Object(BTreeMap::from([("request_id".into(), JsonValue::string(&item.request_id)), ("source_key".into(), JsonValue::string(&item.source_key)), ("feed".into(), JsonValue::string(&item.feed)), ("endpoint".into(), JsonValue::string(&canon_ep)), ("expected_format".into(), JsonValue::string(&item.expected_format)), ("http_status".into(), JsonValue::unsigned(200)), ("cas_root".into(), JsonValue::string(cas_receipt.root.to_hex())), ("raw_sha256".into(), JsonValue::string(&sha256_hex)), ("bytes".into(), JsonValue::unsigned(cas_receipt.total_bytes)), ("retrieved_at_unix".into(), JsonValue::Number(now_secs.to_string()))]));
            let payload = json::encode(&payload_obj).map_err(|e| format!("encode harvest payload: {e}"))?;
            let (cell_src_seq, receipt_digest) = if let Some(ref mut ledger) = self.ledger {
                let head = ledger.head(ContextId::CellSrc);
                let delta = DeltaRecord { kind: "harvest.run".into(), lane: "harvester".into(), subject: item.source_key.clone(), cas_root: Some(cas_receipt.root), refs: Vec::new(), payload };
                let witness = HeadWitness { context: ContextId::CellSrc, subject: "*".into(), expected_seq: head.seq, expected_digest: head.digest };
                let writer = ledger.writer_owner(ContextId::CellSrc).unwrap_or("fplined-CELL-SRC").to_owned();
                let evidence = TimeEvidence::new(TimeSource::DeviceRtc, now, Some(1)).map_err(|e| format!("time evidence: {e}"))?;
                let r = ledger.append_batch(ContextId::CellSrc, format!("batch-src-{}", head.seq + 1), &writer, "m0-dev", self.stack_lock_digest, DurabilityClass::Durable, vec![delta], vec![witness], Some(evidence)).map_err(|e| format!("append CELL-SRC harvest receipt: {e}"))?;
                (r.seq, r.digest.to_hex())
            } else {
                let p_str = String::from_utf8(payload).map_err(|e| format!("utf8 harvest payload: {e}"))?;
                let p_dig = hash(p_str.as_bytes()).to_hex();
                let out_env = JsonValue::Object(BTreeMap::from([("payload_blake3".into(), JsonValue::string(&p_dig)), ("payload_json".into(), JsonValue::string(&p_str))]));
                let out_bytes = json::encode(&out_env).map_err(|e| format!("encode outbox receipt: {e}"))?;
                let safe_name: String = item.request_id.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' }).take(64).collect();
                let prefix = if safe_name.is_empty() { "req" } else { safe_name.as_str() };
                let fname = format!("{prefix}_{}.receipt.json", &p_dig[..32]);
                let out_dir = crate::daemon::ensure_harvester_dir(&self.config.data_dir, Some("outbox"), true)?
                    .ok_or_else(|| "missing harvester outbox".to_owned())?;
                let mut fs_impl = OsDurableFs::default();
                let dur = publish_durable_with_fs(&mut fs_impl, &out_dir, &fname, &out_bytes, IntegrityCheck::Blake3(hash(&out_bytes)), DurabilityClass::Durable, true).map_err(|e| format!("publish outbox receipt: {e}"))?;
                if dur.preserved_existing { fs_impl.flush_dir(&out_dir, fs_impl.flush_mode()).map_err(|e| format!("flush outbox dir: {e}"))?; }
                (0, p_dig)
            };
            Ok((cas_receipt, sha256_hex, cell_src_seq, receipt_digest))
        })();
        let (cas_receipt, sha256_hex, cell_src_seq, receipt_digest) = match persist_res {
            Ok(v) => v,
            Err(e) => {
                let _ = self.governor.complete(&reservation, TransportOutcome::Failure, retry_after, now);
                let _ = self.persist_governor_checkpoint();
                return Err(e);
            }
        };

        // Write immutable per-request checksummed binding (O(1), lockless) for direct <-> outbox switches;
        // always settle the pending governor reservation first if binding publish fails so the feed never wedges (345).
        let bind_res = (|| -> Result<(), String> {
            let b_dir = crate::daemon::ensure_harvester_dir(&self.config.data_dir, Some("bindings"), true)?
                .ok_or_else(|| "missing harvester bindings".to_owned())?;
            let bp_str = String::from_utf8(json::encode(&JsonValue::Object(BTreeMap::from([("request_id".into(), JsonValue::string(&item.request_id)), ("source_key".into(), JsonValue::string(&item.source_key)), ("feed".into(), JsonValue::string(&item.feed)), ("endpoint".into(), JsonValue::string(&canon_ep))]))).map_err(|e| format!("encode binding payload: {e}"))?).map_err(|e| format!("utf8 binding: {e}"))?;
            let benv = json::encode(&JsonValue::Object(BTreeMap::from([("payload_blake3".into(), JsonValue::string(hash(bp_str.as_bytes()).to_hex())), ("payload_json".into(), JsonValue::string(&bp_str))]))).map_err(|e| format!("encode binding env: {e}"))?;
            let mut fs_idx = OsDurableFs::default();
            let dur = publish_durable_with_fs(&mut fs_idx, &b_dir, &format!("{}.json", req_digest.to_hex()), &benv, IntegrityCheck::Blake3(hash(&benv)), DurabilityClass::Durable, true).map_err(|e| format!("publish harvester binding: {e}"))?;
            if dur.preserved_existing { fs_idx.flush_dir(&b_dir, fs_idx.flush_mode()).map_err(|e| format!("flush harvester bindings dir: {e}"))?; }
            Ok(())
        })();
        let gov_res = self.governor.complete(&reservation, TransportOutcome::Http(200), retry_after, now)
            .map_err(|e| format!("governor complete 200: {e}"))
            .and_then(|_| self.persist_governor_checkpoint());
        match (bind_res, gov_res) {
            (Ok(()), Ok(_)) => {}
            (Err(be), Ok(_)) => return Err(be),
            (Ok(()), Err(ge)) => return Err(ge),
            (Err(be), Err(ge)) => return Err(format!("{be}; additionally {ge}")),
        }

        Ok(HarvestItemOutcome::Stored {
            request_id: item.request_id.clone(),
            source_key: item.source_key.clone(),
            endpoint: canon_ep,
            cas_root: cas_receipt.root.to_hex(),
            raw_sha256: sha256_hex,
            bytes: cas_receipt.total_bytes,
            cell_src_seq,
            receipt_digest,
        })
    }

    fn check_binding_file(data_dir: &Path, req_digest: Digest, item: &HarvestWorkItem, canon_ep: &str) -> Result<Option<bool>, String> {
        let Some(b_dir) = crate::daemon::ensure_harvester_dir(data_dir, Some("bindings"), false)? else { return Ok(None); };
        let b_path = b_dir.join(format!("{}.json", req_digest.to_hex()));
        if matches!(fs::symlink_metadata(&b_path), Err(ref e) if e.kind() == std::io::ErrorKind::NotFound) { return Ok(None); }
        let raw = crate::daemon::read_bounded_regular_file(&b_path, json::MAX_BYTES)?;
        let env = json::parse(&raw).map_err(|e| format!("corrupt binding JSON {}: {e}", b_path.display()))?;
        let ps = env.get("payload_json").and_then(JsonValue::as_str).ok_or_else(|| format!("missing payload_json in {}", b_path.display()))?;
        let exp = env.get("payload_blake3").and_then(JsonValue::as_str).ok_or_else(|| format!("missing payload_blake3 in {}", b_path.display()))?;
        if hash(ps.as_bytes()).to_hex() != exp { return Err(format!("corrupt binding checksum in {}", b_path.display())); }
        let v = json::parse(ps.as_bytes()).map_err(|e| format!("corrupt binding payload in {}: {e}", b_path.display()))?;
        if v.get("request_id").and_then(JsonValue::as_str) != Some(item.request_id.as_str()) {
            return Err(format!("binding request_id mismatch in {}", b_path.display()));
        }
        Ok(Some(
            v.get("endpoint").and_then(JsonValue::as_str).is_some_and(|ep| norm_ep(ep) == canon_ep)
                && v.get("source_key").and_then(JsonValue::as_str) == Some(item.source_key.as_str())
                && v.get("feed").and_then(JsonValue::as_str) == Some(item.feed.as_str()),
        ))
    }
}

/// Parse a JSON harvest plan file (`{ "hosts": [...], "items": [...] }`).
pub fn load_plan_file(path: &Path) -> Result<(Vec<HostConfig>, Vec<HarvestWorkItem>), String> {
    let bytes = crate::daemon::read_bounded_regular_file(path, json::MAX_BYTES)?;
    let val = json::parse(&bytes).map_err(|e| format!("parse harvest plan JSON: {e}"))?;
    let JsonValue::Object(root) = val else {
        return Err("harvest plan root must be a JSON object".into());
    };
    let mut hosts = Vec::new();
    match root.get("hosts") {
        None | Some(JsonValue::Null) => {}
        Some(JsonValue::Array(arr)) => {
            for h in arr {
                let JsonValue::Object(hm) = h else { return Err("host entry must be a JSON object".into()); };
                let host = req_str(hm, "host")?;
                let class = parse_host_class(opt_str(hm, "class", "federal_bulk")?)?;
                let initial = opt_u32(hm, "initial_backoff_seconds", 2)?;
                let max = opt_u32(hm, "maximum_backoff_seconds", 60)?;
                hosts.push(HostConfig { host, class, initial_backoff_seconds: initial, maximum_backoff_seconds: max });
            }
        }
        Some(_) => return Err("field 'hosts' must be a JSON array".into()),
    }
    let Some(JsonValue::Array(raw_items)) = root.get("items") else {
        return Err("harvest plan must contain an 'items' array".into());
    };
    let infer_hosts = hosts.is_empty();
    let mut items = Vec::with_capacity(raw_items.len());
    for raw in raw_items {
        let JsonValue::Object(im) = raw else {
            return Err("harvest item must be a JSON object".into());
        };
        let endpoint_raw = req_str(im, "endpoint")?;
        let parsed_ep = parse_endpoint_parts(&endpoint_raw).ok();
        let endpoint = match parsed_ep {
            Some((ref s, ref h, p, ref pq)) => crate::daemon::format_http_endpoint(s, h, p, pq),
            None => endpoint_raw,
        };
        let host_class = parse_host_class(opt_str(im, "host_class", "federal_bulk")?)?;
        let item = HarvestWorkItem {
            request_id: req_str(im, "request_id")?,
            source_key: req_str(im, "source_key")?,
            feed: opt_str(im, "feed", "public.feed")?.to_owned(),
            endpoint,
            host_class,
            requires_api_key: json_bool(im, "requires_api_key", false)?,
            terms_resolved: json_bool(im, "terms_resolved", false)?,
            terms_reviewed_at_unix: opt_i64(im, "terms_reviewed_at_unix", 0)?,
            robots_disallowed: json_bool(im, "robots_disallowed", false)?,
            expected_format: opt_str(im, "expected_format", "application/octet-stream")?.to_owned(),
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
    if hosts.is_empty() { return Err("harvest plan requires at least one host configuration".into()); }
    Ok((hosts, items))
}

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

fn req_str(m: &BTreeMap<String, JsonValue>, key: &str) -> Result<String, String> {
    match m.get(key) {
        Some(JsonValue::String(s)) if !s.is_empty() && s == s.trim() && !s.bytes().any(|b| b < 0x20 || b == 0x7f) => Ok(s.clone()),
        Some(JsonValue::String(_)) => Err(format!("field '{key}' must be a non-empty trimmed control-free string")),
        _ => Err(format!("missing required string field '{key}'")),
    }
}

fn opt_str<'a>(m: &'a BTreeMap<String, JsonValue>, key: &str, default: &'a str) -> Result<&'a str, String> {
    match m.get(key) {
        None => Ok(default),
        Some(JsonValue::String(s)) if !s.is_empty() && s == s.trim() && !s.bytes().any(|b| b < 0x20 || b == 0x7f) => Ok(s.as_str()),
        Some(JsonValue::String(_)) => Err(format!("field '{key}' must be a non-empty trimmed control-free string")),
        Some(_) => Err(format!("field '{key}' must be a string")),
    }
}

fn json_bool(m: &BTreeMap<String, JsonValue>, key: &str, default: bool) -> Result<bool, String> {
    match m.get(key) {
        None => Ok(default),
        Some(JsonValue::Bool(b)) => Ok(*b),
        Some(_) => Err(format!("field '{key}' must be a boolean")),
    }
}

fn opt_u32(m: &BTreeMap<String, JsonValue>, key: &str, default: u32) -> Result<u32, String> {
    match m.get(key) {
        None => Ok(default),
        Some(JsonValue::Number(s)) | Some(JsonValue::String(s)) if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) => {
            s.parse::<u32>().map_err(|_| format!("field '{key}' exceeds u32 range"))
        }
        Some(_) => Err(format!("field '{key}' must be an unsigned u32 integer")),
    }
}

fn opt_i64(m: &BTreeMap<String, JsonValue>, key: &str, default: i64) -> Result<i64, String> {
    match m.get(key) {
        None => Ok(default),
        Some(JsonValue::Number(s)) | Some(JsonValue::String(s)) => {
            let digits = s.strip_prefix('-').unwrap_or(s);
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                return Err(format!("field '{key}' must be an integer"));
            }
            s.parse::<i64>().map_err(|_| format!("field '{key}' exceeds i64 range"))
        }
        Some(_) => Err(format!("field '{key}' must be an integer")),
    }
}

fn norm_ep(ep: &str) -> String {
    parse_endpoint_parts(ep).map_or_else(|_| ep.to_owned(), |(sc, ho, po, pa)| crate::daemon::format_http_endpoint(&sc, &ho, po, &pa))
}

fn parse_endpoint_parts(endpoint: &str) -> Result<(String, String, Option<u16>, String), String> {
    crate::daemon::parse_http_endpoint_parts(endpoint)
}

fn parse_http_response(raw: &[u8], max_bytes: usize) -> Result<TransportResponse, String> {
    let mut slice = raw;
    let mut interim_skips = 0usize;
    let (status, headers, expected_len, is_chunked, body_raw) = loop {
        let split = slice
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .ok_or_else(|| "malformed HTTP response: missing header terminator".to_owned())?;
        let head_str = std::str::from_utf8(&slice[..split])
            .map_err(|e| format!("non-UTF-8 HTTP headers: {e}"))?;
        let rest = &slice[split + 4..];
        let mut lines = head_str.split("\r\n");
        let status_line = lines
            .next()
            .ok_or_else(|| "empty HTTP status line".to_owned())?;
        let status: u16 = status_line
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| format!("unparseable HTTP status line '{status_line}'"))?;
        if (100..200).contains(&status) && interim_skips < 4 {
            interim_skips += 1;
            slice = rest;
            continue;
        }
        let mut headers = Vec::new();
        let mut expected_len: Option<usize> = None;
        let mut is_chunked = false;
        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                let key = k.trim().to_owned();
                let val = v.trim().to_owned();
                if key.eq_ignore_ascii_case("content-length") {
                    if val.is_empty() || !val.bytes().all(|b| b.is_ascii_digit()) {
                        return Err(format!("invalid Content-Length '{val}'"));
                    }
                    let parsed = val
                        .parse::<usize>()
                        .map_err(|_| format!("invalid Content-Length '{val}'"))?;
                    if let Some(prev) = expected_len
                        && prev != parsed
                    {
                        return Err("conflicting duplicate Content-Length headers".into());
                    }
                    expected_len = Some(parsed);
                } else if key.eq_ignore_ascii_case("transfer-encoding")
                    && val.to_ascii_lowercase().contains("chunked")
                {
                    is_chunked = true;
                }
                headers.push((key, val));
            }
        }
        break (status, headers, expected_len, is_chunked, rest);
    };
    if is_chunked && expected_len.is_some() { return Err("ambiguous HTTP response: both Content-Length and Transfer-Encoding: chunked present".into()); }
    let (body, transfer_complete) = if is_chunked {
        decode_chunked_body(body_raw, max_bytes)?
    } else {
        if body_raw.len() > max_bytes {
            return Err(format!(
                "HTTP body length {} exceeds max_bytes {max_bytes}",
                body_raw.len()
            ));
        }
        let complete = expected_len.is_none_or(|n| n == body_raw.len());
        (body_raw.to_vec(), complete)
    };
    Ok(TransportResponse {
        status,
        headers,
        body,
        transfer_complete,
    })
}

fn decode_chunked_body(raw: &[u8], max_bytes: usize) -> Result<(Vec<u8>, bool), String> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < raw.len() {
        let Some(rel) = raw[pos..].windows(2).position(|w| w == b"\r\n") else {
            return Ok((out, false));
        };
        let size_line = std::str::from_utf8(&raw[pos..pos + rel])
            .map_err(|_| "non-UTF-8 chunk size".to_owned())?;
        let (raw_hex, ext_tail) = match size_line.split_once(';') { Some((h, t)) => (h.trim_end_matches([' ', '\t']), Some(t)), None => (size_line, None) };
        let hex_part = raw_hex;
        let is_tchar = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'!' | b'#' | b'$' | b'%' | b'&' | b'\'' | b'*' | b'+' | b'-' | b'.' | b'^' | b'_' | b'`' | b'|' | b'~');
        if let Some(tail) = ext_tail {
            let (mut exts, mut start, mut in_q, mut esc) = (Vec::new(), 0usize, false, false);
            for (idx, b) in tail.bytes().enumerate() {
                if esc { esc = false; } else if in_q && b == b'\\' { esc = true; } else if b == b'"' { in_q = !in_q; } else if !in_q && b == b';' { exts.push(&tail[start..idx]); start = idx + 1; }
            }
            if in_q || esc { return Ok((out, false)); }
            exts.push(&tail[start..]);
            let last_ext = exts.len() - 1;
            if exts.into_iter().enumerate().any(|(idx, ext)| {
                let ext = ext.trim_start_matches([' ', '\t']);
                let ext = if idx < last_ext { ext.trim_end_matches([' ', '\t']) } else { ext };
                let (name, val) = match ext.split_once('=') { Some((n, v)) => (n.trim_end_matches([' ', '\t']), Some(v.trim_start_matches([' ', '\t']))), None => (ext, None) };
                if name.is_empty() || !name.bytes().all(is_tchar) { return true; }
                match val {
                    None => false,
                    Some(v) if v.len() >= 2 && v.starts_with('"') && v.ends_with('"') => {
                        let mut it = v.as_bytes()[1..v.len() - 1].iter().copied();
                        while let Some(b) = it.next() {
                            let c = if b == b'\\' { match it.next() { Some(e) => e, None => return true } } else if b == b'"' { return true; } else { b };
                            if c != b'\t' && !(0x20..=0x7e).contains(&c) { return true; }
                        }
                        false
                    }
                    Some(v) => v.is_empty() || !v.bytes().all(is_tchar),
                }
            }) { return Ok((out, false)); }
        }
        if hex_part.is_empty() || !hex_part.bytes().all(|b| b.is_ascii_hexdigit()) { return Ok((out, false)); }
        let Ok(chunk_len) = usize::from_str_radix(hex_part, 16) else {
            return Ok((out, false));
        };
        pos += rel + 2;
        if chunk_len == 0 {
            let trailer = &raw[pos..];
            let ok_trailer = trailer == b"\r\n"
                || trailer.strip_suffix(b"\r\n\r\n").is_some_and(|hdrs| {
                    std::str::from_utf8(hdrs).is_ok_and(|s| {
                        s.split("\r\n").all(|ln| {
                            ln.split_once(':').is_some_and(|(k, v)| {
                                !k.is_empty()
                                    && k.bytes().all(|b| b > 0x20 && b < 0x7f)
                                    && v.bytes().all(|b| b == b'\t' || (0x20..0x7f).contains(&b))
                            })
                        })
                    })
                });
            return Ok((out, ok_trailer));
        }
        if out.len().saturating_add(chunk_len) > max_bytes {
            return Err(format!("chunked HTTP body exceeds max_bytes {max_bytes}"));
        }
        if pos.saturating_add(chunk_len).saturating_add(2) > raw.len() { return Ok((out, false)); }
        out.extend_from_slice(&raw[pos..pos + chunk_len]);
        pos += chunk_len;
        if &raw[pos..pos + 2] != b"\r\n" { return Ok((out, false)); }
        pos += 2;
    }
    Ok((out, false))
}

#[cfg(test)]
mod tests {
    use super::decode_chunked_body;

    #[test]
    fn chunked_extensions_enforce_rfc9112_tchar_and_quoted_string() {
        assert!(!decode_chunked_body(b"5   ;\r\nhello\r\n0\r\n\r\n", 64).unwrap().1);
        assert!(!decode_chunked_body(b"5;;\r\nhello\r\n0\r\n\r\n", 64).unwrap().1);
        assert!(!decode_chunked_body(b"5;=v\r\nhello\r\n0\r\n\r\n", 64).unwrap().1);
        assert!(!decode_chunked_body(b"5;a b=1\r\nhello\r\n0\r\n\r\n", 64).unwrap().1);
        assert!(!decode_chunked_body(b"5;k=\"unterminated\\\r\nhello\r\n0\r\n\r\n", 64).unwrap().1);
        // W14-SV-5: trailing SP/HTAB after the final chunk-ext before CRLF is invalid per RFC 9112 §7.1.1.
        assert!(!decode_chunked_body(b"5;ext=1   \r\nhello\r\n0\r\n\r\n", 64).unwrap().1);
        assert!(!decode_chunked_body(b"5;ext\t\r\nhello\r\n0\r\n\r\n", 64).unwrap().1);
        assert!(!decode_chunked_body(b"0;ext=1 \r\n\r\n", 64).unwrap().1);
        assert_eq!(decode_chunked_body(b"5;a=1 ;b=2\r\nhello\r\n0\r\n\r\n", 64).unwrap(), (b"hello".to_vec(), true));
        assert_eq!(decode_chunked_body(b"5;ext=1\r\nhello\r\n0\r\n\r\n", 64).unwrap(), (b"hello".to_vec(), true));
        assert_eq!(decode_chunked_body(b"5;k=\"a \\\"b\"\r\nhello\r\n0\r\n\r\n", 64).unwrap(), (b"hello".to_vec(), true));
        assert_eq!(decode_chunked_body(b"5;k=\"a;b\"\r\nhello\r\n0\r\n\r\n", 64).unwrap(), (b"hello".to_vec(), true));
    }
}
