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
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::check_scaffold::{blake3, is_valid_blake3_digest, toml_lite};

static TMP_FILE_SEQ: AtomicU64 = AtomicU64::new(0);

fn build_curl_command(canonical_path: &str) -> Result<Command, String> {
    match canonical_path {
        "/usr/bin/curl" => Ok(Command::new("/usr/bin/curl")),
        "/opt/homebrew/bin/curl" => Ok(Command::new("/opt/homebrew/bin/curl")),
        "/usr/local/bin/curl" => Ok(Command::new("/usr/local/bin/curl")),
        other => Err(format!(
            "client_pin_mismatch: `{other}` is outside the fixed canonical curl allow-list"
        )),
    }
}

pub(crate) const CAPTURELOG_SCHEMA: &str = "fpline.capturelog/1";
const TERMS_MAX_AGE_SECS: i64 = 90 * 86_400;
const PAUSE_AFTER_SIX_FAILURES_SECS: u64 = 24 * 3_600;
const MAX_CONSECUTIVE_FAILURES: u32 = 6;

const REFUSAL_TERMS_UNRESOLVED: u16 = 340;
const REFUSAL_ROBOTS_DISALLOWED: u16 = 341;
const REFUSAL_ACCESS_CONTROL: u16 = 342;
const REFUSAL_RESTRICTED_CLASS: u16 = 343;
const REFUSAL_HOST_BUDGET_EXCEEDED: u16 = 345;

// ============================================================================
// Pure-Rust std-only SHA-256 (FIPS 180-4)
// ============================================================================

pub(crate) mod sha256 {
    const H0: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];

    const K: [u32; 64] = [
        0x428a_2f98, 0x7137_4491, 0xb5c0_fbcf, 0xe9b5_dba5, 0x3956_c25b, 0x59f1_11f1, 0x923f_82a4,
        0xab1c_5ed5, 0xd807_aa98, 0x1283_5b01, 0x2431_85be, 0x550c_7dc3, 0x72be_5d74, 0x80de_b1fe,
        0x9bdc_06a7, 0xc19b_f174, 0xe49b_69c1, 0xefbe_4786, 0x0fc1_9dc6, 0x240c_a1cc, 0x2de9_2c6f,
        0x4a74_84aa, 0x5cb0_a9dc, 0x76f9_88da, 0x983e_5152, 0xa831_c66d, 0xb003_27c8, 0xbf59_7fc7,
        0xc6e0_0bf3, 0xd5a7_9147, 0x06ca_6351, 0x1429_2967, 0x27b7_0a85, 0x2e1b_2138, 0x4d2c_6dfc,
        0x5338_0d13, 0x650a_7354, 0x766a_0abb, 0x81c2_c92e, 0x9272_2c85, 0xa2bf_e8a1, 0xa81a_664b,
        0xc24b_8b70, 0xc76c_51a3, 0xd192_e819, 0xd699_0624, 0xf40e_3585, 0x106a_a070, 0x19a4_c116,
        0x1e37_6c08, 0x2748_774c, 0x34b0_bcb5, 0x391c_0cb3, 0x4ed8_aa4a, 0x5b9c_ca4f, 0x682e_6ff3,
        0x748f_82ee, 0x78a5_636f, 0x84c8_7814, 0x8cc7_0208, 0x90be_fffa, 0xa450_6ceb, 0xbef9_a3f7,
        0xc671_78f2,
    ];

    fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for (i, chunk) in block.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    pub(crate) fn hash(data: &[u8]) -> [u8; 32] {
        let mut state = H0;
        let bit_len = (data.len() as u64).wrapping_mul(8);
        let mut chunks = data.chunks_exact(64);
        for chunk in &mut chunks {
            let mut block = [0u8; 64];
            block.copy_from_slice(chunk);
            compress(&mut state, &block);
        }
        let rem = chunks.remainder();
        let mut pad = [0u8; 64];
        pad[..rem.len()].copy_from_slice(rem);
        pad[rem.len()] = 0x80;
        if rem.len() >= 56 {
            compress(&mut state, &pad);
            pad = [0u8; 64];
        }
        pad[56..64].copy_from_slice(&bit_len.to_be_bytes());
        compress(&mut state, &pad);

        let mut out = [0u8; 32];
        for (i, word) in state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    pub(crate) fn hex_digest(data: &[u8]) -> String {
        let bytes = hash(data);
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut out = String::with_capacity(64);
        for b in bytes {
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0f) as usize] as char);
        }
        out
    }

    pub(crate) fn prefixed_digest(data: &[u8]) -> String {
        format!("sha256:{}", hex_digest(data))
    }
}

pub(crate) fn is_valid_sha256_digest(s: &str) -> bool {
    let Some(hex) = s.strip_prefix("sha256:") else {
        return false;
    };
    hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

// ============================================================================
// Pure-Rust std-only JSON parser & emitter (for fpline.capturelog/1 replay)
// ============================================================================

mod json_lite {
    use std::collections::BTreeMap;

    const MAX_DEPTH: usize = 32;

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(crate) enum Json {
        Null,
        Bool(bool),
        Int(i64),
        Str(String),
        Array(Vec<Json>),
        Object(BTreeMap<String, Json>),
    }

    impl Json {
        pub(crate) fn as_object(&self) -> Option<&BTreeMap<String, Json>> {
            match self {
                Self::Object(m) => Some(m),
                _ => None,
            }
        }

        pub(crate) fn as_str(&self) -> Option<&str> {
            match self {
                Self::Str(s) => Some(s.as_str()),
                _ => None,
            }
        }

        pub(crate) fn as_i64(&self) -> Option<i64> {
            match self {
                Self::Int(n) => Some(*n),
                _ => None,
            }
        }
    }

    pub(crate) fn escape_str(s: &str) -> String {
        let mut out = String::with_capacity(s.len() + 2);
        out.push('"');
        for ch in s.chars() {
            match ch {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                '\u{0008}' => out.push_str("\\b"),
                '\u{000C}' => out.push_str("\\f"),
                c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
                c => out.push(c),
            }
        }
        out.push('"');
        out
    }

    pub(crate) fn opt_str(v: Option<&str>) -> String {
        match v {
            Some(s) => escape_str(s),
            None => "null".to_owned(),
        }
    }

    pub(crate) fn opt_u64(v: Option<u64>) -> String {
        match v {
            Some(n) => n.to_string(),
            None => "null".to_owned(),
        }
    }

    pub(crate) fn opt_u16(v: Option<u16>) -> String {
        match v {
            Some(n) => n.to_string(),
            None => "null".to_owned(),
        }
    }

    pub(crate) fn parse(input: &str) -> Result<Json, String> {
        let mut p = Parser {
            bytes: input.as_bytes(),
            pos: 0,
        };
        let v = p.parse_value(0)?;
        p.skip_ws();
        if p.pos != p.bytes.len() {
            return Err("trailing tokens in JSON line".to_owned());
        }
        Ok(v)
    }

    struct Parser<'a> {
        bytes: &'a [u8],
        pos: usize,
    }

    impl<'a> Parser<'a> {
        fn peek(&self) -> Option<u8> {
            self.bytes.get(self.pos).copied()
        }

        fn skip_ws(&mut self) {
            while let Some(b) = self.peek() {
                if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                    self.pos += 1;
                } else {
                    break;
                }
            }
        }

        fn parse_value(&mut self, depth: usize) -> Result<Json, String> {
            if depth > MAX_DEPTH {
                return Err("JSON nesting depth exceeded".to_owned());
            }
            self.skip_ws();
            match self.peek() {
                Some(b'{') => self.parse_object(depth + 1),
                Some(b'[') => self.parse_array(depth + 1),
                Some(b'"') => Ok(Json::Str(self.parse_string()?)),
                Some(b't') if self.bytes[self.pos..].starts_with(b"true") => {
                    self.pos += 4;
                    Ok(Json::Bool(true))
                }
                Some(b'f') if self.bytes[self.pos..].starts_with(b"false") => {
                    self.pos += 5;
                    Ok(Json::Bool(false))
                }
                Some(b'n') if self.bytes[self.pos..].starts_with(b"null") => {
                    self.pos += 4;
                    Ok(Json::Null)
                }
                Some(b'-' | b'0'..=b'9') => self.parse_int(),
                _ => Err(format!("unexpected JSON token at offset {}", self.pos)),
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
                if self.peek() != Some(b'"') {
                    return Err("expected JSON object string key".to_owned());
                }
                let key = self.parse_string()?;
                self.skip_ws();
                if self.peek() != Some(b':') {
                    return Err("expected `:` after JSON key".to_owned());
                }
                self.pos += 1;
                let val = self.parse_value(depth)?;
                map.insert(key, val);
                self.skip_ws();
                match self.peek() {
                    Some(b',') => self.pos += 1,
                    Some(b'}') => {
                        self.pos += 1;
                        return Ok(Json::Object(map));
                    }
                    _ => return Err("expected `,` or `}` in JSON object".to_owned()),
                }
            }
        }

        fn parse_array(&mut self, depth: usize) -> Result<Json, String> {
            self.pos += 1;
            let mut arr = Vec::new();
            self.skip_ws();
            if self.peek() == Some(b']') {
                self.pos += 1;
                return Ok(Json::Array(arr));
            }
            loop {
                let val = self.parse_value(depth)?;
                arr.push(val);
                self.skip_ws();
                match self.peek() {
                    Some(b',') => self.pos += 1,
                    Some(b']') => {
                        self.pos += 1;
                        return Ok(Json::Array(arr));
                    }
                    _ => return Err("expected `,` or `]` in JSON array".to_owned()),
                }
            }
        }

        fn parse_string(&mut self) -> Result<String, String> {
            self.pos += 1;
            let mut out = String::new();
            while let Some(b) = self.peek() {
                match b {
                    b'"' => {
                        self.pos += 1;
                        return Ok(out);
                    }
                    b'\\' => {
                        self.pos += 1;
                        let Some(esc) = self.peek() else {
                            return Err("truncated JSON escape".to_owned());
                        };
                        self.pos += 1;
                        match esc {
                            b'"' => out.push('"'),
                            b'\\' => out.push('\\'),
                            b'/' => out.push('/'),
                            b'b' => out.push('\u{0008}'),
                            b'f' => out.push('\u{000C}'),
                            b'n' => out.push('\n'),
                            b'r' => out.push('\r'),
                            b't' => out.push('\t'),
                            b'u' => {
                                if self.pos + 4 > self.bytes.len() {
                                    return Err("truncated JSON \\u escape".to_owned());
                                }
                                let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
                                    .map_err(|_| "invalid UTF-8 in \\u escape".to_owned())?;
                                self.pos += 4;
                                let code = u32::from_str_radix(hex, 16)
                                    .map_err(|_| "invalid hex in \\u escape".to_owned())?;
                                let ch = char::from_u32(code)
                                    .ok_or_else(|| "invalid scalar in \\u escape".to_owned())?;
                                out.push(ch);
                            }
                            _ => return Err("unknown JSON escape sequence".to_owned()),
                        }
                    }
                    _ => {
                        let rest = std::str::from_utf8(&self.bytes[self.pos..])
                            .map_err(|_| "invalid UTF-8 in JSON string".to_owned())?;
                        let ch = rest
                            .chars()
                            .next()
                            .ok_or_else(|| "unterminated JSON string".to_owned())?;
                        self.pos += ch.len_utf8();
                        out.push(ch);
                    }
                }
            }
            Err("unterminated JSON string".to_owned())
        }

        fn parse_int(&mut self) -> Result<Json, String> {
            let start = self.pos;
            if self.peek() == Some(b'-') {
                self.pos += 1;
            }
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            let s = std::str::from_utf8(&self.bytes[start..self.pos])
                .map_err(|_| "invalid UTF-8 in JSON int".to_owned())?;
            let n = s
                .parse::<i64>()
                .map_err(|_| format!("invalid JSON integer `{s}`"))?;
            Ok(Json::Int(n))
        }
    }
}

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
            "client_pin_mismatch: executable sha256 mismatch for `{}` (pinned={}, observed={actual_sha256})",
            client.canonical_path, client.executable_sha256
        ));
    }
    let actual_blake3 = blake3::prefixed_digest(&bin_bytes);
    if actual_blake3 != client.executable_blake3 {
        return Err(format!(
            "client_pin_mismatch: executable blake3 mismatch for `{}` (pinned={}, observed={actual_blake3})",
            client.canonical_path, client.executable_blake3
        ));
    }

    let out = build_curl_command(&client.canonical_path)?
        .arg("--version")
        .output()
        .map_err(|e| format!("client_pin_mismatch: failed to query `--version`: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "client_pin_mismatch: `{}` --version exited {:?}",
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
    if !version_line.starts_with(&client.expected_version) {
        return Err(format!(
            "client_pin_mismatch: version banner mismatch (expected prefix `{}`, observed `{version_line}`)",
            client.expected_version
        ));
    }
    Ok(version_line)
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
    if age_secs < 0 || age_secs > TERMS_MAX_AGE_SECS {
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
        format!(
            "{{\"schema\":{},\"event\":{},\"seq\":{},\"prev\":{},\"feed\":{},\"host\":{},\"request_id\":{},\"manifest_sha256\":{},\"terms_sha256\":{},\"client\":{},\"method\":{},\"url\":{},\"started_at\":{},\"ended_at\":{},\"status\":{},\"location\":{},\"etag\":{},\"last_modified\":{},\"content_type\":{},\"content_length\":{},\"retry_after\":{},\"bytes\":{},\"sha256\":{},\"outcome\":{},\"refusal_code\":{},\"budget_before\":{},\"budget_after\":{},\"cooldown_until\":{},\"retry_after_until\":{},\"consecutive_failures\":{},\"jitter_seed\":{},\"slot\":{},\"last_object_sha256\":{}}}",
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
        let get_opt_str = |k: &str| -> Option<String> {
            obj.get(k)
                .and_then(json_lite::Json::as_str)
                .map(str::to_owned)
        };
        let get_u64 = |k: &str| -> Result<u64, String> {
            obj.get(k)
                .and_then(json_lite::Json::as_i64)
                .and_then(|n| u64::try_from(n).ok())
                .ok_or_else(|| format!("missing u64 `{k}`"))
        };
        let get_opt_u64 = |k: &str| -> Option<u64> {
            obj.get(k)
                .and_then(json_lite::Json::as_i64)
                .and_then(|n| u64::try_from(n).ok())
        };
        let get_opt_u16 = |k: &str| -> Option<u16> {
            obj.get(k)
                .and_then(json_lite::Json::as_i64)
                .and_then(|n| u16::try_from(n).ok())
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
        let jitter_seed_str = get_str("jitter_seed")?;
        let jitter_seed = jitter_seed_str
            .parse::<u64>()
            .map_err(|_| format!("invalid jitter_seed `{jitter_seed_str}`"))?;

        Ok(Self {
            event: get_str("event")?,
            seq: get_u64("seq")?,
            prev: get_opt_str("prev"),
            feed: get_str("feed")?,
            host: get_str("host")?,
            request_id: get_str("request_id")?,
            manifest_sha256: get_str("manifest_sha256")?,
            terms_sha256: get_opt_str("terms_sha256"),
            client_name: get_cstr("name")?,
            client_path: get_cstr("path")?,
            client_version: get_cstr("version")?,
            client_executable_sha256: get_cstr("executable_sha256")?,
            client_executable_blake3: get_cstr("executable_blake3")?,
            client_profile_id: get_cstr("profile_id")?,
            client_profile_sha256: get_cstr("profile_sha256")?,
            client_user_agent: get_cstr("user_agent")?,
            method: get_str("method")?,
            url: get_str("url")?,
            started_at: get_str("started_at")?,
            ended_at: get_str("ended_at")?,
            status: get_opt_u16("status"),
            location: get_opt_str("location"),
            etag: get_opt_str("etag"),
            last_modified: get_opt_str("last_modified"),
            content_type: get_opt_str("content_type"),
            content_length: get_opt_u64("content_length"),
            retry_after: get_opt_str("retry_after"),
            bytes: get_opt_u64("bytes"),
            sha256: get_opt_str("sha256"),
            outcome: get_str("outcome")?,
            refusal_code: get_opt_u16("refusal_code"),
            budget_before: get_u64("budget_before")? as u32,
            budget_after: get_u64("budget_after")? as u32,
            cooldown_until: get_opt_str("cooldown_until"),
            retry_after_until: get_opt_str("retry_after_until"),
            consecutive_failures: get_u64("consecutive_failures")? as u32,
            jitter_seed,
            slot: get_opt_str("slot"),
            last_object_sha256: get_opt_str("last_object_sha256"),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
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

impl Default for FeedState {
    fn default() -> Self {
        Self {
            next_seq: 0,
            last_line_sha256: None,
            fenced: false,
            drain_pending: false,
            last_etag: None,
            last_modified: None,
            last_object_sha256: None,
            last_slot: None,
            cooldown_until: None,
            retry_after_until: None,
            consecutive_failures: 0,
            last_budget_after: None,
        }
    }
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

/// Computes remaining budget for `host` in the current window by replaying all feeds
/// sharing `host` from disk (append-only logs). Never resets to a fresh budget on restart!
fn compute_host_remaining_budget(
    capture_dir: &Path,
    manifest: &CaptureManifest,
    host: &str,
    now_epoch: i64,
) -> Result<u32, String> {
    let hb = manifest
        .host_budgets
        .get(host)
        .ok_or_else(|| format!("missing host budget for `{host}`"))?;
    let current_bucket = hb.window.bucket(now_epoch);
    let mut spent: u32 = 0;

    for feed in manifest.feeds.values().filter(|f| f.host == host) {
        let log_path = feed_log_path(capture_dir, &feed.id)?;
        let (entries, _) = read_and_verify_chain(&log_path)?;
        for e in entries {
            let entry_ts = parse_rfc3339_utc_secs(&e.started_at).unwrap_or(0);
            if hb.window.bucket(entry_ts) == current_bucket {
                let delta = e.budget_before.saturating_sub(e.budget_after);
                spent = spent.saturating_add(delta);
            }
        }
    }

    Ok(hb.window_cap.saturating_sub(spent))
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
}

fn parse_http_headers(raw_headers: &[u8]) -> (Option<u16>, BTreeMap<String, String>) {
    let text = String::from_utf8_lossy(raw_headers);
    let mut status = None;
    let mut headers = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if let Some(rest) = line.strip_prefix("HTTP/") {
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

fn execute_pinned_curl(
    client: &ClientPin,
    url: &str,
    etag: Option<&str>,
    last_modified: Option<&str>,
    tmp_dir: &Path,
) -> Result<HttpResponse, String> {
    fs::create_dir_all(tmp_dir)
        .map_err(|e| format!("cannot create curl temp dir {}: {e}", tmp_dir.display()))?;
    let seq = TMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_tag = format!("{}-{seq}", std::process::id());
    let hdr_path = tmp_dir.join(format!("hdr-{tmp_tag}.txt"));
    let body_path = tmp_dir.join(format!("body-{tmp_tag}.bin"));

    let mut cmd = build_curl_command(&client.canonical_path)?;
    cmd.arg("--silent")
        .arg("--show-error")
        .arg("--no-location")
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
        .arg(&hdr_path)
        .arg("-o")
        .arg(&body_path);

    if let Some(tag) = etag {
        cmd.arg("-H").arg(format!("If-None-Match: {tag}"));
    }
    if let Some(lm) = last_modified {
        cmd.arg("-H").arg(format!("If-Modified-Since: {lm}"));
    }

    cmd.arg("--").arg(url);

    let out = cmd
        .output()
        .map_err(|e| format!("failed spawning pinned client `{}`: {e}", client.canonical_path))?;

    let raw_headers = fs::read(&hdr_path).unwrap_or_default();
    let body = fs::read(&body_path).unwrap_or_default();
    let _ = fs::remove_file(&hdr_path);
    let _ = fs::remove_file(&body_path);

    let (status_opt, hdrs) = parse_http_headers(&raw_headers);
    let exit_code = out.status.code().unwrap_or(-1);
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

fn make_base_entry(
    event: &str,
    seq: u64,
    prev: Option<String>,
    manifest: &CaptureManifest,
    feed_id: &str,
    host: &str,
    url: &str,
    terms_sha256: Option<String>,
    client_version: &str,
    now_str: &str,
    budget: u32,
    jitter_seed: u64,
) -> CaptureLogEntry {
    CaptureLogEntry {
        event: event.to_owned(),
        seq,
        prev,
        feed: feed_id.to_owned(),
        host: host.to_owned(),
        request_id: format!("req-{feed_id}-{seq:06}"),
        manifest_sha256: manifest.manifest_sha256.clone(),
        terms_sha256,
        client_name: manifest.client.name.clone(),
        client_path: manifest.client.canonical_path.clone(),
        client_version: client_version.to_owned(),
        client_executable_sha256: manifest.client.executable_sha256.clone(),
        client_executable_blake3: manifest.client.executable_blake3.clone(),
        client_profile_id: manifest.client.profile_id.clone(),
        client_profile_sha256: manifest.client.profile_sha256.clone(),
        client_user_agent: manifest.client.user_agent.clone(),
        method: "GET".to_owned(),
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
    let remaining_budget =
        compute_host_remaining_budget(capture_dir, manifest, &feed.host, opts.now_epoch)?;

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

    let mut entry = make_base_entry(
        "request",
        state.next_seq,
        state.last_line_sha256.clone(),
        manifest,
        &feed.id,
        effective_host,
        target_url_str,
        terms_sha,
        &client_version,
        &now_str,
        remaining_budget,
        opts.jitter_seed,
    );
    entry.consecutive_failures = state.consecutive_failures;
    entry.cooldown_until = state.cooldown_until.clone();
    entry.retry_after_until = state.retry_after_until.clone();
    entry.slot = Some(opts.slot_override.clone().unwrap_or_else(|| now_str.clone()));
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
    if remaining_budget == 0 {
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

    let send_etag = if feed.conditional_get {
        state.last_etag.as_deref()
    } else {
        None
    };
    let send_lm = if feed.conditional_get {
        state.last_modified.as_deref()
    } else {
        None
    };
    let tmp_dir = capture_dir.join(".tmp");
    let resp = execute_pinned_curl(&manifest.client, target_url_str, send_etag, send_lm, &tmp_dir)?;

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

    // Classify response strictly per BD-232 acceptance criteria.
    if let Some(err_detail) = resp.transport_error {
        if err_detail.starts_with("partial_file:") {
            entry.outcome = "gap{incomplete}".to_owned();
        } else if err_detail.starts_with("timeout:") {
            entry.outcome = "gap{in_flight_timeout}".to_owned();
        } else {
            entry.outcome = "error{transport}".to_owned();
        }
        entry.consecutive_failures = state.consecutive_failures.saturating_add(1);
        let wait = compute_backoff_secs(
            hb.backoff_w0_secs,
            hb.backoff_wmax_secs,
            entry.consecutive_failures,
            None,
            opts.jitter_seed,
            entry.seq,
        );
        entry.cooldown_until = Some(format_rfc3339_utc_secs(opts.now_epoch + wait as i64));
        append_log_entry(&log_path, &entry)?;
        return Ok(PollResult {
            entry,
            request_sent: true,
        });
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
            // Never auto-follow! Only an exact allow-listed target could be polled next.
            let target_on_allowlist = resp
                .location
                .as_deref()
                .is_some_and(|loc| manifest.feeds.values().any(|f| f.url == loc));
            entry.outcome = if target_on_allowlist {
                "skipped{redirect_allowlisted}".to_owned()
            } else {
                "refused{redirect_offlist}".to_owned()
            };
            entry.sha256 = None;
        }
        401 | 403 => {
            entry.outcome = "refused{342 AccessControlPresent}".to_owned();
            entry.refusal_code = Some(REFUSAL_ACCESS_CONTROL);
            entry.sha256 = None;
        }
        429 | 503 => {
            entry.consecutive_failures = state.consecutive_failures.saturating_add(1);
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
                append_log_entry(&log_path, &entry)?;
                return Ok(PollResult {
                    entry,
                    request_sent: true,
                });
            }
            // Check expected_bytes if pinned by feed spec (e.g. RM26-6 workbooks).
            if let Some(expected) = feed.expected_bytes
                && (resp.body.len() as u64) != expected
            {
                entry.outcome = "gap{length_mismatch}".to_owned();
                entry.sha256 = None;
                append_log_entry(&log_path, &entry)?;
                return Ok(PollResult {
                    entry,
                    request_sent: true,
                });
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
            entry.consecutive_failures = state.consecutive_failures.saturating_add(1);
            entry.outcome = format!("gap{{http_{other}}}");
            entry.sha256 = None;
        }
    }

    append_log_entry(&log_path, &entry)?;
    Ok(PollResult {
        entry,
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
    let client_version = verify_client_executable(&manifest.client)?;
    let feed = manifest
        .feeds
        .get(feed_id)
        .ok_or_else(|| format!("unknown feed `{feed_id}`"))?;
    let log_path = feed_log_path(capture_dir, &feed.id)?;
    let (entries, last_hash) = read_and_verify_chain(&log_path)?;
    let state = derive_feed_state(&entries, last_hash);
    let now_str = format_rfc3339_utc_secs(now_epoch);
    let budget = compute_host_remaining_budget(capture_dir, manifest, &feed.host, now_epoch)?;

    let mut entry = make_base_entry(
        "gap",
        state.next_seq,
        state.last_line_sha256,
        manifest,
        &feed.id,
        &feed.host,
        &feed.url,
        None,
        &client_version,
        &now_str,
        budget,
        jitter_seed,
    );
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
    let now_str = format_rfc3339_utc_secs(now_epoch);
    let budget = compute_host_remaining_budget(capture_dir, manifest, &feed.host, now_epoch)?;

    let mut entry = make_base_entry(
        "fence_requested",
        state.next_seq,
        state.last_line_sha256,
        manifest,
        &feed.id,
        &feed.host,
        &feed.url,
        None,
        &client_version,
        &now_str,
        budget,
        jitter_seed,
    );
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
    let mut state = derive_feed_state(&entries, last_hash.clone());
    if state.fenced {
        return entries
            .last()
            .cloned()
            .ok_or_else(|| "fenced feed has empty log".to_owned());
    }

    let now_str = format_rfc3339_utc_secs(now_epoch);
    let budget = compute_host_remaining_budget(capture_dir, manifest, &feed.host, now_epoch)?;

    // Step 1: if fence_requested not yet recorded, append it now.
    if !state.drain_pending {
        let mut req_entry = make_base_entry(
            "fence_requested",
            state.next_seq,
            last_hash,
            manifest,
            &feed.id,
            &feed.host,
            &feed.url,
            None,
            &client_version,
            &now_str,
            budget,
            jitter_seed,
        );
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
    if record_inflight_timeout {
        let mut drain_entry = make_base_entry(
            "gap",
            state.next_seq,
            last_hash,
            manifest,
            &feed.id,
            &feed.host,
            &feed.url,
            None,
            &client_version,
            &now_str,
            budget,
            jitter_seed,
        );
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

    // Step 3: freeze final `cursor` entry carrying residual budget, cooldown, Retry-After, failures.
    let mut cursor_entry = make_base_entry(
        "cursor",
        state.next_seq,
        last_hash,
        manifest,
        &feed.id,
        &feed.host,
        &feed.url,
        None,
        &client_version,
        &now_str,
        budget,
        jitter_seed,
    );
    cursor_entry.outcome = "skipped{cursor_frozen}".to_owned();
    cursor_entry.consecutive_failures = state.consecutive_failures;
    cursor_entry.cooldown_until = state.cooldown_until.clone();
    cursor_entry.retry_after_until = state.retry_after_until.clone();
    cursor_entry.slot = state.last_slot.clone();
    cursor_entry.last_object_sha256 = state.last_object_sha256.clone();
    last_hash = Some(append_log_entry(&log_path, &cursor_entry)?);
    entries.push(cursor_entry);
    state = derive_feed_state(&entries, last_hash.clone());

    // Step 4: append `fenced` entry.
    let mut fenced_entry = make_base_entry(
        "fenced",
        state.next_seq,
        last_hash,
        manifest,
        &feed.id,
        &feed.host,
        &feed.url,
        None,
        &client_version,
        &now_str,
        budget,
        jitter_seed,
    );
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

/// Verifies a feed's capture log hash chain, every captured object's exact SHA-256 on disk,
/// and (when `check_handoff = true`) BD-050 handoff readiness:
/// - feed is fenced with a frozen `cursor` entry immediately preceding `fenced`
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
    let mut final_cursor = None;
    let mut fenced = false;

    if check_handoff {
        let Some(m) = manifest else {
            return Err("handoff_verify: --manifest is required for handoff verification".to_owned());
        };
        verify_client_executable(&m.client)?;
    }

    for e in &entries {
        if let Some(m) = manifest {
            if e.client_executable_sha256 != m.client.executable_sha256
                || e.client_executable_blake3 != m.client.executable_blake3
            {
                return Err(format!(
                    "handoff_client_pin_mismatch at seq {}: receipt client digest does not match manifest",
                    e.seq
                ));
            }
            if e.client_profile_sha256 != m.client.profile_sha256 {
                return Err(format!(
                    "handoff_client_profile_drift at seq {}: receipt profile_sha256 does not match manifest",
                    e.seq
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
            let Some(hex) = sha.strip_prefix("sha256:") else {
                return Err(format!(
                    "capture_invalid_sha256 at seq {}: `{sha}`",
                    e.seq
                ));
            };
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
        }
        if e.event == "cursor" {
            final_cursor = Some(e.clone());
        }
        if e.event == "fenced" {
            fenced = true;
        }
    }

    if check_handoff {
        if !fenced {
            return Err(format!("handoff_not_fenced: feed `{feed_id}` has no `fenced` entry"));
        }
        if final_cursor.is_none() {
            return Err(format!("handoff_no_cursor: feed `{feed_id}` has no frozen `cursor` entry"));
        }
    }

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
        _ => {
            let resp = "HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\nnot found";
            let _ = stream.write_all(resp.as_bytes());
        }
    }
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
    // SHA-256 NIST reference vectors
    // ------------------------------------------------------------------------

    #[test]
    fn sha256_matches_nist_vectors() {
        assert_eq!(
            sha256::hex_digest(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256::hex_digest(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256::hex_digest(&vec![b'a'; 55]),
            "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318"
        );
        assert_eq!(
            sha256::hex_digest(&vec![b'a'; 56]),
            "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a"
        );
        assert_eq!(
            sha256::hex_digest(&vec![b'a'; 64]),
            "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb"
        );
        let seq: Vec<u8> = (0..1025).map(|i| (i % 251) as u8).collect();
        assert_eq!(
            sha256::hex_digest(&seq),
            "bc0b6b10b89b9487a12fda2a8cc13194e7091c217aabf8b92846274026f4bcd0"
        );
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

    #[test]
    fn hash_exact() {
        let srv = RunningFixtureServer::start();
        let tmp = TempTestDir::new("hash-exact");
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
                jitter_seed: 3,
                slot_override: None,
            },
        )
        .expect("rss capture");
        assert_eq!(res.entry.outcome, "captured");
        let logged_sha = res.entry.sha256.as_deref().expect("logged sha256");
        let expected_bytes =
            fs::read(fixtures_dir().join("ecollection-rss-2026-11-27-shape.xml")).unwrap();
        assert_eq!(logged_sha, sha256::prefixed_digest(&expected_bytes));

        let hex = logged_sha.strip_prefix("sha256:").unwrap();
        let stored_bytes = fs::read(cap_dir.join("ferc.ecollection.rss/objects").join(hex)).unwrap();
        assert_eq!(stored_bytes, expected_bytes);

        let rep = verify_feed_capture(&cap_dir, "ferc.ecollection.rss", Some(&manifest), false)
            .expect("verify clean");
        assert_eq!(rep.objects_verified, 1);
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
        // Flip 1 byte in line 0 (`req-ferc` -> `req-Xerc`).
        lines[0] = lines[0].replacen("req-ferc", "req-Xerc", 1);
        fs::write(&log_path, format!("{}\n", lines.join("\n"))).unwrap();

        let err = read_and_verify_chain(&log_path).expect_err("tampered chain must fail");
        assert!(
            err.contains("seq 1"),
            "chain break must pinpoint seq 1 (whose prev hashes line 0), got: {err}"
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

        // 1. Pin mismatch: flip 1 hex digit of executable_sha256.
        let mut pin_bad = valid_manifest.clone();
        let last_ch = if pin_bad.client.executable_sha256.ends_with('0') { '1' } else { '0' };
        pin_bad.client.executable_sha256.pop();
        pin_bad.client.executable_sha256.push(last_ch);
        let err_pin = poll_feed(
            &pin_bad,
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
        .expect_err("pin mismatch must fail before execution");
        assert!(err_pin.contains("client_pin_mismatch"));
        assert_eq!(srv.total_hits(), hits_before);
        assert_eq!(fs::read(&log_path).unwrap(), before_bytes);

        // 2. Same-version substituted binary: executable emits identical `--version`, different SHA-256.
        let sub_path = tmp.path().join("fake-curl.sh");
        fs::write(
            &sub_path,
            format!("#!/bin/sh\necho \"{} (substituted)\"\n", valid_manifest.client.expected_version),
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&sub_path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&sub_path, perms).unwrap();
        }
        let mut sub_manifest = valid_manifest.clone();
        sub_manifest.client.canonical_path = sub_path.display().to_string();
        let err_sub = poll_feed(
            &sub_manifest,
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
        .expect_err("same-version substituted binary must be caught by digest pin");
        assert!(err_sub.contains("client_pin_mismatch"));
        assert_eq!(srv.total_hits(), hits_before);
        assert_eq!(fs::read(&log_path).unwrap(), before_bytes);

        // 3. Unbound invocation / profile drift: flip follow_redirects = true.
        let mut drift_manifest = valid_manifest.clone();
        drift_manifest.client.follow_redirects = true;
        let err_drift = poll_feed(
            &drift_manifest,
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
        .expect_err("profile drift must be caught before invocation");
        assert!(err_drift.contains("client_profile_drift"));
        assert_eq!(srv.total_hits(), hits_before);
        assert_eq!(fs::read(&log_path).unwrap(), before_bytes);

        // Handoff verifier must ALSO reject all three bad manifests!
        complete_fence_drain_and_freeze(
            &valid_manifest,
            &cap_dir,
            "ferc.ecollection.rss",
            now + 120,
            9,
            false,
        )
        .unwrap();
        assert!(verify_feed_capture(&cap_dir, "ferc.ecollection.rss", Some(&valid_manifest), true).is_ok());
        assert!(verify_feed_capture(&cap_dir, "ferc.ecollection.rss", Some(&pin_bad), true).is_err());
        assert!(verify_feed_capture(&cap_dir, "ferc.ecollection.rss", Some(&sub_manifest), true).is_err());
        assert!(verify_feed_capture(&cap_dir, "ferc.ecollection.rss", Some(&drift_manifest), true).is_err());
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

    #[test]
    fn production_feeds_and_terms_manifest_valid() {
        let root = repo_root();
        let manifest_path = root.join("xtask/capture/feeds.toml");
        let raw = fs::read(&manifest_path).expect("xtask/capture/feeds.toml must exist");
        let manifest =
            parse_manifest_bytes(&raw, &manifest_path.display().to_string()).expect("valid feeds.toml");
        verify_client_profile(&manifest.client).expect("valid production client profile");
        assert!(!manifest.client.loopback_test_only);
        assert_eq!(manifest.feeds.len(), 9, "BD-232 defines exactly 9 allow-listed feeds");
        for expected_id in [
            "ferc.ecollection.rss",
            "ferc.elibrary.rm26-6.nopr",
            "ferc.elibrary.rm26-6.final",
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

        // Verify all 4 host terms files parse cleanly and fail closed (340) while `unknown`.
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
            if t.automated_access == "unknown" {
                let sample_url = parse_url(&format!("https://{host}/")).unwrap();
                let err = check_terms_and_robots(Some(&t), &sample_url, &manifest.client.user_agent, now)
                    .expect_err("unknown terms reading must fail closed with 340");
                assert_eq!(err.code, Some(340));
            }
        }
    }
}
