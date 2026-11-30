//! `xtask check-deps` — BD-004 dependency, licence, L-3/L-4, profile-binding, and
//! INT-AS-001 one-package-id enforcement.
//!
//! Std-only by workspace design (`xtask/Cargo.toml` has zero external dependencies).
//!
//! Exit codes:
//! - `0`: all checks passed cleanly
//! - `1`: CI diagnostic failure (banned crate, floating source, local sibling path,
//!        licence/rider denial, L-3 `#![feature]`/`unsafe` violation, unadmitted feature,
//!        or profile/receipt mismatch)
//! - `2`: CLI usage error
//! - `8`: product refusal `FPLINE-REF-501` (`SecondAsupersyncId`)

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

// ============================================================================
// Constants: Canonical policies, digests, layer map, and refusal metadata
// ============================================================================

/// Product refusal emitted by BD-004 (the only product refusal code this bead emits).
pub const REFUSAL_SECOND_ASUPERSYNC_ID: &str = "FPLINE-REF-501";
pub const REFUSAL_SECOND_ASUPERSYNC_TITLE: &str = "SecondAsupersyncId";
pub const EXIT_REFUSAL_501: u8 = 8;

/// Canonical FD-AS-00 crates.io checksum for `asupersync =0.7.0` (§40.2).
#[cfg(test)]
pub const FD_AS_00_CHECKSUM: &str =
    "dd9be531765145b804069bc42322f736ef5b03e73717f0ff139110126eca7bf2";

/// Canonical BLAKE3 digests of the unmodified MIT-with-OpenAI/Anthropic-Rider LICENSE.
/// Verified against `LICENSE` (byte-identical to `frankensim/LICENSE`, `asupersync/LICENSE`,
/// and `frankensqlite/LICENSE`).
pub const RIDER_FULL_LICENSE_BLAKE3: &str =
    "1a54e7681c481b4eeeb3f5c324ff4229036e9480b6822ed3b3f310602ece6d7d";
pub const RIDER_L18_44_BLAKE3: &str =
    "3b3e6a0e7ad389b8126f8d3a57f799bcd37d478d2453af99f4c96e543747c7a3";
pub const RIDER_L12_62_BLAKE3: &str =
    "10f03634813284f774bfd82e0fd5d93b7b845571c343293fc05fd2eb1b853495";
pub const RIDER_CARGO_DENY_HASH: i64 = 0x3e2e_0c66;
pub const RIDER_LICENSE_REF: &str = "LicenseRef-MIT-With-OpenAI-Anthropic-Rider";

const RIDER_L12_START: &str = "ADDITIONAL RIDER / RESTRICTION (OpenAI / Anthropic):";
const RIDER_L62_END: &str = "policies by contract or otherwise.";
const RIDER_L18_START: &str = "\"Restricted Parties\" means OpenAI, L.L.C.;";
const RIDER_L44_END: &str = "Derivative Works must include this rider provision unmodified.";

/// Rule L-4 (§42.2) + INT-AS-001 (c) (§52.4) unconditional production closure bans.
/// Checked case-insensitively (`highs` matches `HiGHS`, `highs`, `highs-sys`).
pub const L4_UNCONDITIONAL_BANS: &[&str] = &[
    "tokio",
    "hyper",
    "reqwest",
    "axum",
    "async-std",
    "smol",
    "rusqlite",
    "sqlx",
    "arrow",
    "parquet",
    "polars",
    "petgraph",
    "ort",
    "fastembed",
    "tantivy",
    "highs",
    "highs-sys",
    "rand",
];

/// Direct dependency bans for production `fpline-*` crates (§42.2 L-4).
pub const L4_DIRECT_ONLY_BANS: &[&str] = &["chrono", "time"];

/// Allowed fallback names in `registries/build_profiles.toml` (BD-005 schema).
pub const ALLOWED_FALLBACKS: &[&str] = &["KILL-FSQL", "cli-only-tui", "KILL-MCP"];

/// Allowed edge classes in `registries/build_profiles.toml`.
pub const ALLOWED_EDGE_CLASSES: &[&str] = &[
    "normal",
    "build",
    "dev",
    "lab-only",
    "separate-process",
];

/// Satellite workspace crate names (§40.3, §42.3).
pub const SATELLITE_CRATES: &[&str] = &[
    "fpline-mcp",
    "fpline-fa-conformance",
    "fpline-simbridge",
];

/// Canonical §42.3 crate-to-layer map (all 75 crates). Used for layer-aware rules
/// such as `rayon` prohibition in K and E layers (allowed in T lab profiles).
const CRATE_LAYERS: &[(&str, &str)] = &[
    ("fpline-core", "S0"),
    ("fpline-formats", "S0"),
    ("fpline-units", "S0"),
    ("fpline-money", "S0"),
    ("fpline-time", "S0"),
    ("fpline-crs", "S0"),
    ("fpline-registry", "S0"),
    ("fpline-envelope", "S0"),
    ("fpline-runtime", "R"),
    ("fpline-ledger", "R"),
    ("fpline-object", "R"),
    ("fpline-projection", "R"),
    ("fpline-claim", "K"),
    ("fpline-authz", "K"),
    ("fpline-automata", "K"),
    ("fpline-forecast", "K"),
    ("fpline-cos", "K"),
    ("fpline-regscreen", "K"),
    ("fpline-ratebase", "K"),
    ("fpline-tariff", "K"),
    ("fpline-decide", "K"),
    ("fpline-books", "K"),
    ("fpline-alignment", "K"),
    ("fpline-materials", "K"),
    ("fpline-thermo", "K"),
    ("fpline-eos", "K"),
    ("fpline-assay", "K"),
    ("fpline-evidence", "K"),
    ("fpline-numerics", "K"),
    ("fpline-prover", "K"),
    ("fpline-hub", "E"),
    ("fpline-hydro", "E"),
    ("fpline-liquids", "E"),
    ("fpline-surrogate", "E"),
    ("fpline-gasday", "K"),
    ("fpline-batch", "K"),
    ("fpline-firm", "K"),
    ("fpline-cushion", "E"),
    ("fpline-cryo", "K"),
    ("fpline-blowdown", "K"),
    ("fpline-openseason", "K"),
    ("fpline-dealroom", "K"),
    ("fpline-pigtrap", "K"),
    ("fpline-girth", "K"),
    ("fpline-integrity", "K"),
    ("fpline-hoop", "E"),
    ("fpline-console", "E"),
    ("fpline-tailboard", "K"),
    ("fpline-stamp", "K"),
    ("fpline-harvest", "V"),
    ("fpline-filing", "V"),
    ("fpline-xbrl", "V"),
    ("fpline-crosswalk", "V"),
    ("fpline-synth", "E"),
    ("fpline-fa-bridge", "V"),
    ("fpline-simworker", "V"),
    ("fpline-retrieve", "V"),
    ("fpline-gym-contract", "K"),
    ("fpline-gym-world", "E"),
    ("fpline-gym-shadow", "E"),
    ("fpline-gym-scored", "K"),
    ("fpline-gym-battery", "E"),
    ("fpline-gym-reallane", "K"),
    ("fpline-gym-verify", "T"),
    ("fpline-service", "H"),
    ("fpline-verbs", "U"),
    ("fpline-cli", "U"),
    ("fpline-tui", "U"),
    ("fpline-lab", "T"),
    ("fpline-coupon", "T"),
    ("fpline-matdb-pack", "T"),
    ("xtask", "T"),
    ("fpline-mcp", "satellite"),
    ("fpline-fa-conformance", "satellite"),
    ("fpline-simbridge", "satellite"),
];

// ============================================================================
// Pure-Rust BLAKE3 implementation (official specification, zero unsafe)
// ============================================================================

const BLAKE3_CHUNK_LEN: usize = 1024;
const BLAKE3_BLOCK_LEN: usize = 64;

const BLAKE3_CHUNK_START: u32 = 1 << 0;
const BLAKE3_CHUNK_END: u32 = 1 << 1;
const BLAKE3_PARENT: u32 = 1 << 2;
const BLAKE3_ROOT: u32 = 1 << 3;

const BLAKE3_IV: [u32; 8] = [
    0x6A09E667, 0xBB67AE85, 0x3C6EF372, 0xA54FF53A, 0x510E527F, 0x9B05688C, 0x1F83D9AB,
    0x5BE0CD19,
];

const BLAKE3_MSG_PERMUTATION: [usize; 16] = [
    2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8,
];

fn blake3_g(state: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize, mx: u32, my: u32) {
    state[a] = state[a].wrapping_add(state[b]).wrapping_add(mx);
    state[d] = (state[d] ^ state[a]).rotate_right(16);
    state[c] = state[c].wrapping_add(state[d]);
    state[b] = (state[b] ^ state[c]).rotate_right(12);
    state[a] = state[a].wrapping_add(state[b]).wrapping_add(my);
    state[d] = (state[d] ^ state[a]).rotate_right(8);
    state[c] = state[c].wrapping_add(state[d]);
    state[b] = (state[b] ^ state[c]).rotate_right(7);
}

fn blake3_round(state: &mut [u32; 16], m: &[u32; 16]) {
    // Columns
    blake3_g(state, 0, 4, 8, 12, m[0], m[1]);
    blake3_g(state, 1, 5, 9, 13, m[2], m[3]);
    blake3_g(state, 2, 6, 10, 14, m[4], m[5]);
    blake3_g(state, 3, 7, 11, 15, m[6], m[7]);
    // Diagonals
    blake3_g(state, 0, 5, 10, 15, m[8], m[9]);
    blake3_g(state, 1, 6, 11, 12, m[10], m[11]);
    blake3_g(state, 2, 7, 8, 13, m[12], m[13]);
    blake3_g(state, 3, 4, 9, 14, m[14], m[15]);
}

fn blake3_permute(m: &mut [u32; 16]) {
    let mut permuted = [0u32; 16];
    for i in 0..16 {
        permuted[i] = m[BLAKE3_MSG_PERMUTATION[i]];
    }
    *m = permuted;
}

fn blake3_compress(
    chaining_value: &[u32; 8],
    block_words: &[u32; 16],
    counter: u64,
    block_len: u32,
    flags: u32,
) -> [u32; 16] {
    let mut state = [
        chaining_value[0],
        chaining_value[1],
        chaining_value[2],
        chaining_value[3],
        chaining_value[4],
        chaining_value[5],
        chaining_value[6],
        chaining_value[7],
        BLAKE3_IV[0],
        BLAKE3_IV[1],
        BLAKE3_IV[2],
        BLAKE3_IV[3],
        counter as u32,
        (counter >> 32) as u32,
        block_len,
        flags,
    ];
    let mut block = *block_words;
    for round_idx in 0..7 {
        blake3_round(&mut state, &block);
        if round_idx < 6 {
            blake3_permute(&mut block);
        }
    }
    for i in 0..8 {
        state[i] ^= state[i + 8];
        state[i + 8] ^= chaining_value[i];
    }
    state
}

fn blake3_first_8_words(state: [u32; 16]) -> [u32; 8] {
    [
        state[0], state[1], state[2], state[3], state[4], state[5], state[6], state[7],
    ]
}

fn blake3_words_from_le_bytes(bytes: &[u8; 64]) -> [u32; 16] {
    let mut words = [0u32; 16];
    for (i, chunk) in bytes.chunks_exact(4).enumerate() {
        words[i] = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
    }
    words
}

struct Blake3Output {
    input_cv: [u32; 8],
    block_words: [u32; 16],
    counter: u64,
    block_len: u32,
    flags: u32,
}

impl Blake3Output {
    fn chaining_value(&self) -> [u32; 8] {
        blake3_first_8_words(blake3_compress(
            &self.input_cv,
            &self.block_words,
            self.counter,
            self.block_len,
            self.flags,
        ))
    }

    fn root_hash_bytes(&self) -> [u8; 32] {
        let words = blake3_first_8_words(blake3_compress(
            &self.input_cv,
            &self.block_words,
            0,
            self.block_len,
            self.flags | BLAKE3_ROOT,
        ));
        let mut out = [0u8; 32];
        for (i, w) in words.iter().enumerate() {
            let le = w.to_le_bytes();
            out[i * 4..i * 4 + 4].copy_from_slice(&le);
        }
        out
    }
}

struct Blake3ChunkState {
    cv: [u32; 8],
    chunk_counter: u64,
    block: [u8; BLAKE3_BLOCK_LEN],
    block_len: u8,
    blocks_compressed: u8,
}

impl Blake3ChunkState {
    fn new(chunk_counter: u64) -> Self {
        Self {
            cv: BLAKE3_IV,
            chunk_counter,
            block: [0u8; BLAKE3_BLOCK_LEN],
            block_len: 0,
            blocks_compressed: 0,
        }
    }

    fn len(&self) -> usize {
        BLAKE3_BLOCK_LEN * (self.blocks_compressed as usize) + (self.block_len as usize)
    }

    fn start_flag(&self) -> u32 {
        if self.blocks_compressed == 0 {
            BLAKE3_CHUNK_START
        } else {
            0
        }
    }

    fn update(&mut self, mut input: &[u8]) {
        while !input.is_empty() {
            if usize::from(self.block_len) == BLAKE3_BLOCK_LEN {
                let block_words = blake3_words_from_le_bytes(&self.block);
                self.cv = blake3_first_8_words(blake3_compress(
                    &self.cv,
                    &block_words,
                    self.chunk_counter,
                    BLAKE3_BLOCK_LEN as u32,
                    self.start_flag(),
                ));
                self.blocks_compressed += 1;
                self.block = [0u8; BLAKE3_BLOCK_LEN];
                self.block_len = 0;
            }
            let want = BLAKE3_BLOCK_LEN - usize::from(self.block_len);
            let take = want.min(input.len());
            let start = usize::from(self.block_len);
            self.block[start..start + take].copy_from_slice(&input[..take]);
            self.block_len += take as u8;
            input = &input[take..];
        }
    }

    fn output(&self) -> Blake3Output {
        Blake3Output {
            input_cv: self.cv,
            block_words: blake3_words_from_le_bytes(&self.block),
            counter: self.chunk_counter,
            block_len: u32::from(self.block_len),
            flags: self.start_flag() | BLAKE3_CHUNK_END,
        }
    }
}

fn blake3_parent_output(left_cv: [u32; 8], right_cv: [u32; 8]) -> Blake3Output {
    let mut block_words = [0u32; 16];
    block_words[0..8].copy_from_slice(&left_cv);
    block_words[8..16].copy_from_slice(&right_cv);
    Blake3Output {
        input_cv: BLAKE3_IV,
        block_words,
        counter: 0,
        block_len: BLAKE3_BLOCK_LEN as u32,
        flags: BLAKE3_PARENT,
    }
}

pub fn blake3_hex(mut input: &[u8]) -> String {
    let mut chunk_state = Blake3ChunkState::new(0);
    let mut cv_stack: Vec<[u32; 8]> = Vec::new();

    while !input.is_empty() {
        if chunk_state.len() == BLAKE3_CHUNK_LEN {
            let mut new_cv = chunk_state.output().chaining_value();
            let mut total_chunks = chunk_state.chunk_counter + 1;
            while total_chunks & 1 == 0 {
                if let Some(left_cv) = cv_stack.pop() {
                    new_cv = blake3_parent_output(left_cv, new_cv).chaining_value();
                }
                total_chunks >>= 1;
            }
            cv_stack.push(new_cv);
            chunk_state = Blake3ChunkState::new(chunk_state.chunk_counter + 1);
        }
        let want = BLAKE3_CHUNK_LEN - chunk_state.len();
        let take = want.min(input.len());
        chunk_state.update(&input[..take]);
        input = &input[take..];
    }

    let mut output = chunk_state.output();
    while let Some(left_cv) = cv_stack.pop() {
        output = blake3_parent_output(left_cv, output.chaining_value());
    }
    let bytes = output.root_hash_bytes();
    let mut hex = String::with_capacity(64);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

pub fn blake3_digest(input: &[u8]) -> String {
    format!("blake3:{}", blake3_hex(input))
}

// ============================================================================
// Minimal, strict std-only JSON parser & canonical serializer
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Number(String),
    Str(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

impl JsonValue {
    pub fn as_object(&self) -> Option<&BTreeMap<String, JsonValue>> {
        match self {
            JsonValue::Object(m) => Some(m),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[JsonValue]> {
        match self {
            JsonValue::Array(a) => Some(a),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            JsonValue::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            JsonValue::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&JsonValue> {
        self.as_object().and_then(|m| m.get(key))
    }

    /// Canonical compact JSON encoding (keys sorted via BTreeMap, no extra whitespace).
    pub fn to_canonical_json(&self) -> String {
        let mut out = String::new();
        self.write_canonical(&mut out);
        out
    }

    fn write_canonical(&self, out: &mut String) {
        match self {
            JsonValue::Null => out.push_str("null"),
            JsonValue::Bool(true) => out.push_str("true"),
            JsonValue::Bool(false) => out.push_str("false"),
            JsonValue::Number(n) => out.push_str(n),
            JsonValue::Str(s) => write_json_string(s, out),
            JsonValue::Array(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    item.write_canonical(out);
                }
                out.push(']');
            }
            JsonValue::Object(map) => {
                out.push('{');
                for (i, (k, v)) in map.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_json_string(k, out);
                    out.push(':');
                    v.write_canonical(out);
                }
                out.push('}');
            }
        }
    }
}

fn write_json_string(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            bytes: src.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\t' | b'\n' | b'\r' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Result<JsonValue, String> {
        self.skip_ws();
        let b = self
            .peek()
            .ok_or_else(|| format!("unexpected EOF at byte {}", self.pos))?;
        match b {
            b'n' => self.parse_literal(b"null", JsonValue::Null),
            b't' => self.parse_literal(b"true", JsonValue::Bool(true)),
            b'f' => self.parse_literal(b"false", JsonValue::Bool(false)),
            b'"' => self.parse_string().map(JsonValue::Str),
            b'[' => self.parse_array(),
            b'{' => self.parse_object(),
            b'-' | b'0'..=b'9' => self.parse_number(),
            other => Err(format!(
                "unexpected byte '{}' at byte {}",
                other as char, self.pos
            )),
        }
    }

    fn parse_literal(&mut self, lit: &[u8], val: JsonValue) -> Result<JsonValue, String> {
        if self.bytes[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Ok(val)
        } else {
            Err(format!("invalid literal at byte {}", self.pos))
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return Err(format!("expected '\"' at byte {}", self.pos));
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = self
                    .peek()
                    .ok_or_else(|| "unterminated escape in JSON string".to_string())?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{08}'),
                    b'f' => out.push('\u{0C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code) {
                            if !self.bytes[self.pos..].starts_with(b"\\u") {
                                return Err("unpaired high surrogate in JSON string".to_string());
                            }
                            self.pos += 2;
                            let low = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err("invalid low surrogate in JSON string".to_string());
                            }
                            let cp =
                                0x10000 + (((u32::from(code) - 0xD800) << 10) | (u32::from(low) - 0xDC00));
                            let ch = char::from_u32(cp)
                                .ok_or_else(|| "invalid unicode scalar in JSON".to_string())?;
                            out.push(ch);
                        } else {
                            let ch = char::from_u32(u32::from(code))
                                .ok_or_else(|| "invalid unicode scalar in JSON".to_string())?;
                            out.push(ch);
                        }
                    }
                    other => {
                        return Err(format!(
                            "invalid JSON escape \\{} at byte {}",
                            other as char, self.pos
                        ));
                    }
                }
            } else {
                // Decode UTF-8 scalar cleanly.
                let rest = std::str::from_utf8(&self.bytes[self.pos..])
                    .map_err(|e| format!("invalid UTF-8 in JSON string: {e}"))?;
                let ch = rest
                    .chars()
                    .next()
                    .ok_or_else(|| "unexpected EOF in JSON string".to_string())?;
                if (ch as u32) < 0x20 {
                    return Err(format!("unescaped control char at byte {}", self.pos));
                }
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        Err("unterminated JSON string".to_string())
    }

    fn parse_hex4(&mut self) -> Result<u16, String> {
        if self.pos + 4 > self.bytes.len() {
            return Err("truncated \\uXXXX escape".to_string());
        }
        let s = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
            .map_err(|e| format!("invalid hex escape: {e}"))?;
        let val = u16::from_str_radix(s, 16)
            .map_err(|_| format!("invalid hex escape '\\u{s}'"))?;
        self.pos += 4;
        Ok(val)
    }

    fn parse_number(&mut self) -> Result<JsonValue, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                self.pos += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err(format!("invalid JSON number at byte {start}")),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(format!("invalid fractional JSON number at byte {start}"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(format!("invalid exponent in JSON number at byte {start}"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|e| format!("UTF-8 error in number: {e}"))?;
        Ok(JsonValue::Number(s.to_string()))
    }

    fn parse_array(&mut self) -> Result<JsonValue, String> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(items));
                }
                _ => return Err(format!("expected ',' or ']' at byte {}", self.pos)),
            }
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, String> {
        self.pos += 1; // '{'
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(format!("expected ':' at byte {}", self.pos));
            }
            self.pos += 1;
            let val = self.parse_value()?;
            map.insert(key, val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(map));
                }
                _ => return Err(format!("expected ',' or '}}' at byte {}", self.pos)),
            }
        }
    }
}

pub fn parse_json(src: &str) -> Result<JsonValue, String> {
    let mut p = JsonParser::new(src);
    let val = p.parse_value()?;
    p.skip_ws();
    if p.pos != p.bytes.len() {
        return Err(format!("trailing bytes in JSON at byte {}", p.pos));
    }
    Ok(val)
}

// ============================================================================
// Minimal, strict std-only TOML parser (tables, array-of-tables, inline tables,
// multiline arrays, strings, ints/hex, bools)
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum TomlValue {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Array(Vec<TomlValue>),
    Table(BTreeMap<String, TomlValue>),
}

impl TomlValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            TomlValue::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i64> {
        match self {
            TomlValue::Int(i) => Some(*i),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            TomlValue::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[TomlValue]> {
        match self {
            TomlValue::Array(a) => Some(a),
            _ => None,
        }
    }

    pub fn as_table(&self) -> Option<&BTreeMap<String, TomlValue>> {
        match self {
            TomlValue::Table(t) => Some(t),
            _ => None,
        }
    }
}

struct TomlParser<'a> {
    bytes: &'a [u8],
    pos: usize,
    line: usize,
}

impl<'a> TomlParser<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            bytes: src.as_bytes(),
            pos: 0,
            line: 1,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let b = self.peek()?;
        self.pos += 1;
        if b == b'\n' {
            self.line += 1;
        }
        Some(b)
    }

    fn skip_inline_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t')) {
            self.pos += 1;
        }
    }

    fn skip_ws_and_comments(&mut self) {
        loop {
            match self.peek() {
                Some(b' ' | b'\t' | b'\r' | b'\n') => {
                    self.bump();
                }
                Some(b'#') => {
                    while let Some(b) = self.bump() {
                        if b == b'\n' {
                            break;
                        }
                    }
                }
                _ => break,
            }
        }
    }

    fn skip_rest_of_line(&mut self) -> Result<(), String> {
        self.skip_inline_ws();
        match self.peek() {
            None => Ok(()),
            Some(b'\n') => {
                self.bump();
                Ok(())
            }
            Some(b'\r') => {
                self.bump();
                if self.peek() == Some(b'\n') {
                    self.bump();
                }
                Ok(())
            }
            Some(b'#') => {
                while let Some(b) = self.bump() {
                    if b == b'\n' {
                        break;
                    }
                }
                Ok(())
            }
            Some(other) => Err(format!(
                "TOML line {}: unexpected trailing character '{}'",
                self.line, other as char
            )),
        }
    }

    fn parse_document(&mut self) -> Result<BTreeMap<String, TomlValue>, String> {
        let mut root = BTreeMap::new();
        let mut current_path: Vec<(String, bool)> = Vec::new(); // (segment, is_array_last)

        loop {
            self.skip_ws_and_comments();
            let Some(b) = self.peek() else {
                break;
            };
            if b == b'[' {
                self.bump();
                if self.peek() == Some(b'[') {
                    // [[array.of.tables]]
                    self.bump();
                    let keys = self.parse_dotted_key()?;
                    self.skip_inline_ws();
                    if self.bump() != Some(b']') || self.bump() != Some(b']') {
                        return Err(format!("TOML line {}: expected ']]'", self.line));
                    }
                    self.skip_rest_of_line()?;
                    let path = ensure_array_table(&mut root, &keys, self.line)?;
                    current_path = path;
                } else {
                    // [table.path]
                    let keys = self.parse_dotted_key()?;
                    self.skip_inline_ws();
                    if self.bump() != Some(b']') {
                        return Err(format!("TOML line {}: expected ']'", self.line));
                    }
                    self.skip_rest_of_line()?;
                    let path = ensure_table(&mut root, &keys, self.line)?;
                    current_path = path;
                }
            } else {
                let keys = self.parse_dotted_key()?;
                self.skip_inline_ws();
                if self.bump() != Some(b'=') {
                    return Err(format!("TOML line {}: expected '='", self.line));
                }
                self.skip_inline_ws();
                let val = self.parse_value()?;
                self.skip_rest_of_line()?;
                let tbl = resolve_table_mut(&mut root, &current_path, self.line)?;
                insert_dotted(tbl, &keys, val, self.line)?;
            }
        }
        Ok(root)
    }

    fn parse_dotted_key(&mut self) -> Result<Vec<String>, String> {
        let mut keys = Vec::new();
        loop {
            self.skip_inline_ws();
            keys.push(self.parse_simple_key()?);
            self.skip_inline_ws();
            if self.peek() == Some(b'.') {
                self.bump();
            } else {
                break;
            }
        }
        if keys.is_empty() {
            return Err(format!("TOML line {}: empty key", self.line));
        }
        Ok(keys)
    }

    fn parse_simple_key(&mut self) -> Result<String, String> {
        match self.peek() {
            Some(b'"') => self.parse_basic_string(),
            Some(b'\'') => self.parse_literal_string(),
            Some(b) if is_bare_key_byte(b) => {
                let start = self.pos;
                while matches!(self.peek(), Some(c) if is_bare_key_byte(c)) {
                    self.pos += 1;
                }
                let s = std::str::from_utf8(&self.bytes[start..self.pos])
                    .map_err(|e| format!("TOML line {}: invalid UTF-8 key: {e}", self.line))?;
                Ok(s.to_string())
            }
            _ => Err(format!("TOML line {}: expected key", self.line)),
        }
    }

    fn parse_value(&mut self) -> Result<TomlValue, String> {
        self.skip_inline_ws();
        let b = self
            .peek()
            .ok_or_else(|| format!("TOML line {}: expected value", self.line))?;
        match b {
            b'"' => self.parse_basic_string().map(TomlValue::Str),
            b'\'' => self.parse_literal_string().map(TomlValue::Str),
            b'[' => self.parse_array(),
            b'{' => self.parse_inline_table(),
            _ => self.parse_scalar(),
        }
    }

    fn parse_basic_string(&mut self) -> Result<String, String> {
        if self.bytes[self.pos..].starts_with(b"\"\"\"") {
            self.pos += 3;
            if self.peek() == Some(b'\n') {
                self.bump();
            } else if self.bytes[self.pos..].starts_with(b"\r\n") {
                self.pos += 2;
                self.line += 1;
            }
            let mut out = String::new();
            while self.pos < self.bytes.len() {
                if self.bytes[self.pos..].starts_with(b"\"\"\"") {
                    self.pos += 3;
                    return Ok(out);
                }
                self.push_string_char(&mut out, true)?;
            }
            return Err(format!(
                "TOML line {}: unterminated multiline string",
                self.line
            ));
        }
        self.bump(); // '"'
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            if self.peek() == Some(b'"') {
                self.bump();
                return Ok(out);
            }
            self.push_string_char(&mut out, false)?;
        }
        Err(format!("TOML line {}: unterminated string", self.line))
    }

    fn push_string_char(&mut self, out: &mut String, allow_nl: bool) -> Result<(), String> {
        let b = self
            .peek()
            .ok_or_else(|| format!("TOML line {}: unexpected EOF in string", self.line))?;
        if b == b'\\' {
            self.bump();
            let esc = self
                .bump()
                .ok_or_else(|| format!("TOML line {}: unterminated escape", self.line))?;
            match esc {
                b'"' => out.push('"'),
                b'\\' => out.push('\\'),
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                b'b' => out.push('\u{08}'),
                b'f' => out.push('\u{0C}'),
                b'\n' | b'\r' if allow_nl => {
                    while matches!(self.peek(), Some(b' ' | b'\t' | b'\r' | b'\n')) {
                        self.bump();
                    }
                }
                other => {
                    return Err(format!(
                        "TOML line {}: unsupported escape \\{}",
                        self.line, other as char
                    ));
                }
            }
            Ok(())
        } else if (b == b'\n' || b == b'\r') && !allow_nl {
            Err(format!("TOML line {}: newline inside string", self.line))
        } else {
            let rest = std::str::from_utf8(&self.bytes[self.pos..])
                .map_err(|e| format!("TOML line {}: invalid UTF-8: {e}", self.line))?;
            let ch = rest
                .chars()
                .next()
                .ok_or_else(|| format!("TOML line {}: unexpected EOF", self.line))?;
            out.push(ch);
            for _ in 0..ch.len_utf8() {
                self.bump();
            }
            Ok(())
        }
    }

    fn parse_literal_string(&mut self) -> Result<String, String> {
        self.bump(); // '\''
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b == b'\'' {
                let s = std::str::from_utf8(&self.bytes[start..self.pos])
                    .map_err(|e| format!("TOML line {}: invalid UTF-8: {e}", self.line))?;
                self.bump();
                return Ok(s.to_string());
            }
            if b == b'\n' {
                return Err(format!(
                    "TOML line {}: newline in literal string",
                    self.line
                ));
            }
            self.bump();
        }
        Err(format!(
            "TOML line {}: unterminated literal string",
            self.line
        ))
    }

    fn parse_array(&mut self) -> Result<TomlValue, String> {
        self.bump(); // '['
        let mut items = Vec::new();
        loop {
            self.skip_ws_and_comments();
            if self.peek() == Some(b']') {
                self.bump();
                return Ok(TomlValue::Array(items));
            }
            items.push(self.parse_value()?);
            self.skip_ws_and_comments();
            match self.peek() {
                Some(b',') => {
                    self.bump();
                }
                Some(b']') => {
                    self.bump();
                    return Ok(TomlValue::Array(items));
                }
                _ => {
                    return Err(format!(
                        "TOML line {}: expected ',' or ']' in array",
                        self.line
                    ));
                }
            }
        }
    }

    fn parse_inline_table(&mut self) -> Result<TomlValue, String> {
        self.bump(); // '{'
        let mut map = BTreeMap::new();
        self.skip_inline_ws();
        if self.peek() == Some(b'}') {
            self.bump();
            return Ok(TomlValue::Table(map));
        }
        loop {
            self.skip_inline_ws();
            if self.peek() == Some(b'}') {
                self.bump();
                return Ok(TomlValue::Table(map));
            }
            let keys = self.parse_dotted_key()?;
            self.skip_inline_ws();
            if self.bump() != Some(b'=') {
                return Err(format!(
                    "TOML line {}: expected '=' in inline table",
                    self.line
                ));
            }
            self.skip_inline_ws();
            let val = self.parse_value()?;
            insert_dotted(&mut map, &keys, val, self.line)?;
            self.skip_inline_ws();
            match self.peek() {
                Some(b',') => {
                    self.bump();
                }
                Some(b'}') => {
                    self.bump();
                    return Ok(TomlValue::Table(map));
                }
                _ => {
                    return Err(format!(
                        "TOML line {}: expected ',' or '}}' in inline table",
                        self.line
                    ));
                }
            }
        }
    }

    fn parse_scalar(&mut self) -> Result<TomlValue, String> {
        let start = self.pos;
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b',' | b']' | b'}' | b'#') {
                break;
            }
            self.pos += 1;
        }
        let raw = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|e| format!("TOML line {}: invalid UTF-8 scalar: {e}", self.line))?;
        if raw == "true" {
            return Ok(TomlValue::Bool(true));
        }
        if raw == "false" {
            return Ok(TomlValue::Bool(false));
        }
        let clean = raw.replace('_', "");
        if let Some(hex) = clean.strip_prefix("0x") {
            let v = i64::from_str_radix(hex, 16)
                .map_err(|_| format!("TOML line {}: invalid hex integer '{raw}'", self.line))?;
            return Ok(TomlValue::Int(v));
        }
        if let Ok(v) = clean.parse::<i64>() {
            return Ok(TomlValue::Int(v));
        }
        if let Ok(v) = clean.parse::<f64>() {
            return Ok(TomlValue::Float(v));
        }
        Err(format!("TOML line {}: invalid value '{raw}'", self.line))
    }
}

fn is_bare_key_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

fn ensure_array_table(
    root: &mut BTreeMap<String, TomlValue>,
    keys: &[String],
    line: usize,
) -> Result<Vec<(String, bool)>, String> {
    let mut cur = root;
    let mut path = Vec::new();
    for (idx, k) in keys.iter().enumerate() {
        let is_last = idx + 1 == keys.len();
        if is_last {
            let entry = cur
                .entry(k.clone())
                .or_insert_with(|| TomlValue::Array(Vec::new()));
            let TomlValue::Array(arr) = entry else {
                return Err(format!("TOML line {line}: '{k}' is not an array of tables"));
            };
            arr.push(TomlValue::Table(BTreeMap::new()));
            path.push((k.clone(), true));
            return Ok(path);
        } else {
            let entry = cur
                .entry(k.clone())
                .or_insert_with(|| TomlValue::Table(BTreeMap::new()));
            match entry {
                TomlValue::Table(t) => {
                    path.push((k.clone(), false));
                    cur = t;
                }
                TomlValue::Array(arr) => {
                    let Some(TomlValue::Table(t)) = arr.last_mut() else {
                        return Err(format!("TOML line {line}: '{k}' array has no table"));
                    };
                    path.push((k.clone(), true));
                    cur = t;
                }
                _ => {
                    return Err(format!("TOML line {line}: '{k}' is not a table"));
                }
            }
        }
    }
    Ok(path)
}

fn ensure_table(
    root: &mut BTreeMap<String, TomlValue>,
    keys: &[String],
    line: usize,
) -> Result<Vec<(String, bool)>, String> {
    let mut cur = root;
    let mut path = Vec::new();
    for k in keys {
        let entry = cur
            .entry(k.clone())
            .or_insert_with(|| TomlValue::Table(BTreeMap::new()));
        match entry {
            TomlValue::Table(t) => {
                path.push((k.clone(), false));
                cur = t;
            }
            TomlValue::Array(arr) => {
                let Some(TomlValue::Table(t)) = arr.last_mut() else {
                    return Err(format!("TOML line {line}: '{k}' array has no table"));
                };
                path.push((k.clone(), true));
                cur = t;
            }
            _ => {
                return Err(format!("TOML line {line}: '{k}' is not a table"));
            }
        }
    }
    Ok(path)
}

fn resolve_table_mut<'a>(
    root: &'a mut BTreeMap<String, TomlValue>,
    path: &[(String, bool)],
    line: usize,
) -> Result<&'a mut BTreeMap<String, TomlValue>, String> {
    let mut cur = root;
    for (k, is_arr) in path {
        let val = cur
            .get_mut(k)
            .ok_or_else(|| format!("TOML line {line}: missing table '{k}'"))?;
        if *is_arr {
            let TomlValue::Array(arr) = val else {
                return Err(format!("TOML line {line}: expected array '{k}'"));
            };
            let Some(TomlValue::Table(t)) = arr.last_mut() else {
                return Err(format!("TOML line {line}: empty array table '{k}'"));
            };
            cur = t;
        } else {
            let TomlValue::Table(t) = val else {
                return Err(format!("TOML line {line}: expected table '{k}'"));
            };
            cur = t;
        }
    }
    Ok(cur)
}

fn insert_dotted(
    tbl: &mut BTreeMap<String, TomlValue>,
    keys: &[String],
    val: TomlValue,
    line: usize,
) -> Result<(), String> {
    let mut cur = tbl;
    for (idx, k) in keys.iter().enumerate() {
        if idx + 1 == keys.len() {
            if cur.contains_key(k) {
                return Err(format!("TOML line {line}: duplicate key '{k}'"));
            }
            cur.insert(k.clone(), val);
            return Ok(());
        }
        let entry = cur
            .entry(k.clone())
            .or_insert_with(|| TomlValue::Table(BTreeMap::new()));
        let TomlValue::Table(next) = entry else {
            return Err(format!("TOML line {line}: '{k}' is not a table"));
        };
        cur = next;
    }
    Ok(())
}

pub fn parse_toml(src: &str) -> Result<BTreeMap<String, TomlValue>, String> {
    let mut p = TomlParser::new(src);
    p.parse_document()
}

// ============================================================================
// BuildProfile manifest & receipt structures (BD-004, BD-005, §40.2)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessSpec {
    pub os_user: String,
    pub role: String,
    pub package: String,
    pub uses_runtime: bool,
    pub satellite: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildProfile {
    pub id: String,
    pub binaries: Vec<String>,
    pub features: BTreeMap<String, Vec<String>>,
    pub target_triple: String,
    pub milestone: String,
    pub fallbacks: Vec<String>,
    pub process: BTreeMap<String, ProcessSpec>,
    pub edge_classes_allowed: Vec<String>,
}

impl BuildProfile {
    pub fn has_fallback(&self, name: &str) -> bool {
        self.fallbacks.iter().any(|f| f == name)
    }

    pub fn allows_edge_class(&self, cls: &str) -> bool {
        self.edge_classes_allowed.iter().any(|c| c == cls)
    }

    pub fn is_satellite(&self) -> bool {
        self.allows_edge_class("separate-process")
            || self.process.values().any(|p| p.satellite)
    }

    pub fn is_lab_only(&self) -> bool {
        self.allows_edge_class("lab-only")
    }

    /// Order-independent canonical JSON value for digest computation.
    pub fn to_canonical_json_value(&self) -> JsonValue {
        let mut bins = self.binaries.clone();
        bins.sort();
        let mut fallbacks = self.fallbacks.clone();
        fallbacks.sort();
        let mut edges = self.edge_classes_allowed.clone();
        edges.sort();

        let mut feat_obj = BTreeMap::new();
        for (pkg, feats) in &self.features {
            let mut sorted = feats.clone();
            sorted.sort();
            sorted.dedup();
            feat_obj.insert(
                pkg.clone(),
                JsonValue::Array(sorted.into_iter().map(JsonValue::Str).collect()),
            );
        }

        let mut proc_obj = BTreeMap::new();
        for (bin, spec) in &self.process {
            let mut p = BTreeMap::new();
            p.insert("os_user".to_string(), JsonValue::Str(spec.os_user.clone()));
            p.insert("package".to_string(), JsonValue::Str(spec.package.clone()));
            p.insert("role".to_string(), JsonValue::Str(spec.role.clone()));
            p.insert("satellite".to_string(), JsonValue::Bool(spec.satellite));
            p.insert(
                "uses_runtime".to_string(),
                JsonValue::Bool(spec.uses_runtime),
            );
            proc_obj.insert(bin.clone(), JsonValue::Object(p));
        }

        let mut m = BTreeMap::new();
        m.insert(
            "binaries".to_string(),
            JsonValue::Array(bins.into_iter().map(JsonValue::Str).collect()),
        );
        m.insert(
            "edge_classes_allowed".to_string(),
            JsonValue::Array(edges.into_iter().map(JsonValue::Str).collect()),
        );
        m.insert(
            "fallbacks".to_string(),
            JsonValue::Array(fallbacks.into_iter().map(JsonValue::Str).collect()),
        );
        m.insert("features".to_string(), JsonValue::Object(feat_obj));
        m.insert("id".to_string(), JsonValue::Str(self.id.clone()));
        m.insert(
            "milestone".to_string(),
            JsonValue::Str(self.milestone.clone()),
        );
        m.insert("process".to_string(), JsonValue::Object(proc_obj));
        m.insert(
            "target_triple".to_string(),
            JsonValue::Str(self.target_triple.clone()),
        );
        JsonValue::Object(m)
    }

    pub fn row_digest(&self) -> String {
        blake3_digest(self.to_canonical_json_value().to_canonical_json().as_bytes())
    }
}

#[derive(Debug, Clone)]
pub struct BuildProfilesManifest {
    pub profiles: BTreeMap<String, BuildProfile>,
    pub canonical_digest: String,
}

pub fn parse_build_profiles_toml(src: &str) -> Result<BuildProfilesManifest, String> {
    let root = parse_toml(src)?;

    for k in root.keys() {
        if k != "schema" && k != "profile" {
            return Err(format!("build_profiles.toml: unknown top-level field '{k}'"));
        }
    }

    let schema = root
        .get("schema")
        .and_then(TomlValue::as_int)
        .ok_or_else(|| "build_profiles.toml: missing integer 'schema = 1'".to_string())?;
    if schema != 1 {
        return Err(format!(
            "build_profiles.toml: unsupported schema {schema} (expected 1)"
        ));
    }

    let mut profiles = BTreeMap::new();
    if let Some(arr_val) = root.get("profile") {
        let arr = arr_val
            .as_array()
            .ok_or_else(|| "build_profiles.toml: 'profile' must be an array of tables".to_string())?;
        for (idx, item) in arr.iter().enumerate() {
            let tbl = item
                .as_table()
                .ok_or_else(|| format!("build_profiles.toml: profile[{idx}] must be a table"))?;
            let profile = parse_one_profile(tbl, idx)?;
            if profiles.contains_key(&profile.id) {
                return Err(format!(
                    "build_profiles.toml: duplicate profile id '{}'",
                    profile.id
                ));
            }
            profiles.insert(profile.id.clone(), profile);
        }
    }

    let mut canonical_root = BTreeMap::new();
    canonical_root.insert("schema".to_string(), JsonValue::Number(schema.to_string()));
    let mut prof_list = Vec::new();
    for p in profiles.values() {
        prof_list.push(p.to_canonical_json_value());
    }
    canonical_root.insert("profiles".to_string(), JsonValue::Array(prof_list));
    let canonical_digest = blake3_digest(
        JsonValue::Object(canonical_root)
            .to_canonical_json()
            .as_bytes(),
    );

    Ok(BuildProfilesManifest {
        profiles,
        canonical_digest,
    })
}

fn parse_one_profile(
    tbl: &BTreeMap<String, TomlValue>,
    idx: usize,
) -> Result<BuildProfile, String> {
    const ALLOWED_KEYS: &[&str] = &[
        "id",
        "binaries",
        "features",
        "target_triple",
        "milestone",
        "fallbacks",
        "process",
        "edge_classes_allowed",
    ];
    for k in tbl.keys() {
        if !ALLOWED_KEYS.contains(&k.as_str()) {
            return Err(format!(
                "build_profiles.toml: profile[{idx}] has unknown field '{k}'"
            ));
        }
    }

    let id = tbl
        .get("id")
        .and_then(TomlValue::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("build_profiles.toml: profile[{idx}] missing non-empty 'id'"))?
        .to_string();

    let binaries = parse_string_array(tbl.get("binaries"), &id, "binaries")?;
    if binaries.is_empty() {
        return Err(format!(
            "build_profiles.toml: profile '{id}' has empty 'binaries'"
        ));
    }

    let target_triple = tbl
        .get("target_triple")
        .and_then(TomlValue::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("build_profiles.toml: profile '{id}' missing 'target_triple'"))?
        .to_string();

    let milestone = tbl
        .get("milestone")
        .and_then(TomlValue::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("build_profiles.toml: profile '{id}' missing 'milestone'"))?
        .to_string();

    let fallbacks = parse_string_array(tbl.get("fallbacks"), &id, "fallbacks")?;
    for fb in &fallbacks {
        if !ALLOWED_FALLBACKS.contains(&fb.as_str()) {
            return Err(format!(
                "build_profiles.toml: profile '{id}' has unknown fallback '{fb}'"
            ));
        }
    }

    let edge_classes_allowed =
        parse_string_array(tbl.get("edge_classes_allowed"), &id, "edge_classes_allowed")?;
    if edge_classes_allowed.is_empty() {
        return Err(format!(
            "build_profiles.toml: profile '{id}' has empty 'edge_classes_allowed'"
        ));
    }
    for ec in &edge_classes_allowed {
        if !ALLOWED_EDGE_CLASSES.contains(&ec.as_str()) {
            return Err(format!(
                "build_profiles.toml: profile '{id}' has unknown edge class '{ec}'"
            ));
        }
    }

    let mut features = BTreeMap::new();
    let feat_tbl = tbl
        .get("features")
        .and_then(TomlValue::as_table)
        .ok_or_else(|| format!("build_profiles.toml: profile '{id}' missing table 'features'"))?;
    for (pkg, v) in feat_tbl {
        let arr = parse_string_array(Some(v), &id, &format!("features.{pkg}"))?;
        features.insert(pkg.clone(), arr);
    }

    let mut process = BTreeMap::new();
    let proc_tbl = tbl
        .get("process")
        .and_then(TomlValue::as_table)
        .ok_or_else(|| format!("build_profiles.toml: profile '{id}' missing table 'process'"))?;
    for (bin, v) in proc_tbl {
        let pt = v.as_table().ok_or_else(|| {
            format!("build_profiles.toml: profile '{id}' process.{bin} must be a table")
        })?;
        for pk in pt.keys() {
            if !matches!(
                pk.as_str(),
                "os_user" | "role" | "package" | "uses_runtime" | "satellite"
            ) {
                return Err(format!(
                    "build_profiles.toml: profile '{id}' process.{bin} has unknown field '{pk}'"
                ));
            }
        }
        let os_user = pt
            .get("os_user")
            .and_then(TomlValue::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                format!("build_profiles.toml: profile '{id}' process.{bin} missing 'os_user'")
            })?
            .to_string();
        let role = pt
            .get("role")
            .and_then(TomlValue::as_str)
            .unwrap_or("service")
            .to_string();
        let package = pt
            .get("package")
            .and_then(TomlValue::as_str)
            .unwrap_or(bin.as_str())
            .to_string();
        let uses_runtime = pt
            .get("uses_runtime")
            .and_then(TomlValue::as_bool)
            .unwrap_or(true);
        let satellite = pt
            .get("satellite")
            .and_then(TomlValue::as_bool)
            .unwrap_or(false);
        process.insert(
            bin.clone(),
            ProcessSpec {
                os_user,
                role,
                package,
                uses_runtime,
                satellite,
            },
        );
    }
    for bin in &binaries {
        if !process.contains_key(bin) {
            return Err(format!(
                "build_profiles.toml: profile '{id}' binary '{bin}' missing process entry"
            ));
        }
    }

    Ok(BuildProfile {
        id,
        binaries,
        features,
        target_triple,
        milestone,
        fallbacks,
        process,
        edge_classes_allowed,
    })
}

fn parse_string_array(
    val: Option<&TomlValue>,
    profile_id: &str,
    field: &str,
) -> Result<Vec<String>, String> {
    let arr = val
        .and_then(TomlValue::as_array)
        .ok_or_else(|| format!("build_profiles.toml: profile '{profile_id}' missing array '{field}'"))?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let s = item.as_str().ok_or_else(|| {
            format!("build_profiles.toml: profile '{profile_id}' field '{field}' must contain strings")
        })?;
        out.push(s.to_string());
    }
    Ok(out)
}

#[derive(Debug, Clone)]
pub struct ProfileReceipt {
    pub profile_id: String,
    pub invocation_mode: String,
    pub cargo_argv: Vec<String>,
    pub manifest_digest: String,
    pub profile_row_digest: String,
    pub resolved_graph_digest: String,
    pub lock_digest: String,
    pub declared_features: BTreeMap<String, Vec<String>>,
}

pub fn parse_profile_receipt_json(src: &str) -> Result<ProfileReceipt, String> {
    let val = parse_json(src)?;
    let req_str = |k: &str| -> Result<String, String> {
        val.get(k)
            .and_then(JsonValue::as_str)
            .map(ToOwned::to_owned)
            .ok_or_else(|| format!("profile receipt missing string field '{k}'"))
    };
    let cargo_argv = val
        .get("cargo_argv")
        .and_then(JsonValue::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(JsonValue::as_str)
                .map(ToOwned::to_owned)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let mut declared_features = BTreeMap::new();
    if let Some(obj) = val.get("declared_features").and_then(JsonValue::as_object) {
        for (pkg, feats_val) in obj {
            let mut feats = Vec::new();
            if let Some(arr) = feats_val.as_array() {
                for f in arr {
                    if let Some(s) = f.as_str() {
                        feats.push(s.to_string());
                    }
                }
            }
            feats.sort();
            feats.dedup();
            declared_features.insert(pkg.clone(), feats);
        }
    }

    Ok(ProfileReceipt {
        profile_id: req_str("profile_id")?,
        invocation_mode: req_str("invocation_mode")?,
        cargo_argv,
        manifest_digest: req_str("manifest_digest")?,
        profile_row_digest: req_str("profile_row_digest")?,
        resolved_graph_digest: req_str("resolved_graph_digest")?,
        lock_digest: req_str("lock_digest")?,
        declared_features,
    })
}

// ============================================================================
// deny.toml policy parser & SPDX expression evaluator
// ============================================================================

#[derive(Debug, Clone)]
pub struct DenyPolicy {
    pub allowed_licenses: BTreeSet<String>,
    pub clarified_rider_crates: BTreeSet<String>,
    pub denied_crates: BTreeSet<String>,
    pub allow_registries: BTreeSet<String>,
    pub allow_git: BTreeSet<String>,
    pub unknown_registry: String,
    pub unknown_git: String,
    pub required_git_spec: Option<String>,
}

pub fn parse_deny_toml(src: &str) -> Result<DenyPolicy, String> {
    let root = parse_toml(src)?;

    let mut allowed_licenses = BTreeSet::new();
    let mut clarified_rider_crates = BTreeSet::new();
    if let Some(lic) = root.get("licenses").and_then(TomlValue::as_table) {
        if let Some(arr) = lic.get("allow").and_then(TomlValue::as_array) {
            for item in arr {
                if let Some(s) = item.as_str() {
                    allowed_licenses.insert(s.to_string());
                }
            }
        }
        if let Some(clarifies) = lic.get("clarify").and_then(TomlValue::as_array) {
            for item in clarifies {
                if let Some(t) = item.as_table() {
                    let expr = t.get("expression").and_then(TomlValue::as_str).unwrap_or("");
                    let krate = t.get("crate").and_then(TomlValue::as_str).unwrap_or("");
                    let hash_ok = t
                        .get("license-files")
                        .and_then(TomlValue::as_array)
                        .is_some_and(|files| {
                            files.iter().any(|f| {
                                f.as_table()
                                    .and_then(|ft| ft.get("hash"))
                                    .and_then(TomlValue::as_int)
                                    == Some(RIDER_CARGO_DENY_HASH)
                            })
                        });
                    if expr == RIDER_LICENSE_REF && !krate.is_empty() && hash_ok {
                        clarified_rider_crates.insert(krate.to_string());
                    }
                }
            }
        }
    }

    let mut denied_crates = BTreeSet::new();
    if let Some(bans) = root.get("bans").and_then(TomlValue::as_table)
        && let Some(arr) = bans.get("deny").and_then(TomlValue::as_array)
    {
        for item in arr {
            if let Some(s) = item.as_str() {
                denied_crates.insert(s.to_ascii_lowercase());
            } else if let Some(t) = item.as_table() {
                if let Some(name) = t
                    .get("name")
                    .or_else(|| t.get("crate"))
                    .and_then(TomlValue::as_str)
                {
                    let base = name.split('@').next().unwrap_or(name);
                    denied_crates.insert(base.to_ascii_lowercase());
                }
            }
        }
    }

    let mut allow_registries = BTreeSet::new();
    let mut allow_git = BTreeSet::new();
    let mut unknown_registry = "warn".to_string();
    let mut unknown_git = "warn".to_string();
    let mut required_git_spec = None;

    if let Some(sources) = root.get("sources").and_then(TomlValue::as_table) {
        if let Some(s) = sources.get("unknown-registry").and_then(TomlValue::as_str) {
            unknown_registry = s.to_string();
        }
        if let Some(s) = sources.get("unknown-git").and_then(TomlValue::as_str) {
            unknown_git = s.to_string();
        }
        if let Some(s) = sources.get("required-git-spec").and_then(TomlValue::as_str) {
            required_git_spec = Some(s.to_string());
        }
        if let Some(arr) = sources.get("allow-registry").and_then(TomlValue::as_array) {
            for item in arr {
                if let Some(s) = item.as_str() {
                    allow_registries.insert(s.trim_end_matches('/').to_string());
                }
            }
        }
        if let Some(arr) = sources.get("allow-git").and_then(TomlValue::as_array) {
            for item in arr {
                if let Some(s) = item.as_str() {
                    allow_git.insert(normalize_git_url(s));
                }
            }
        }
    }

    Ok(DenyPolicy {
        allowed_licenses,
        clarified_rider_crates,
        denied_crates,
        allow_registries,
        allow_git,
        unknown_registry,
        unknown_git,
        required_git_spec,
    })
}

fn normalize_git_url(url: &str) -> String {
    let without_prefix = url.strip_prefix("git+").unwrap_or(url);
    let base = without_prefix
        .split('#')
        .next()
        .unwrap_or(without_prefix)
        .split('?')
        .next()
        .unwrap_or(without_prefix);
    base.trim_end_matches('/')
        .trim_end_matches(".git")
        .to_string()
}

/// Evaluates an SPDX expression (supports `OR`, `/`, `AND`, `WITH`, and parentheses)
/// against an allow-list.
pub fn spdx_expression_allowed(expr: &str, allowed: &BTreeSet<String>) -> bool {
    let tokens = tokenize_spdx(expr);
    if tokens.is_empty() {
        return false;
    }
    let mut pos = 0usize;
    let Ok(result) = parse_spdx_or(&tokens, &mut pos, allowed) else {
        return false;
    };
    pos == tokens.len() && result
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum SpdxTok {
    LParen,
    RParen,
    And,
    Or,
    Ident(String),
}

fn tokenize_spdx(expr: &str) -> Vec<SpdxTok> {
    let mut raw = Vec::new();
    let mut cur = String::new();
    for ch in expr.chars() {
        match ch {
            '(' => {
                if !cur.is_empty() {
                    raw.push(std::mem::take(&mut cur));
                }
                raw.push("(".to_string());
            }
            ')' => {
                if !cur.is_empty() {
                    raw.push(std::mem::take(&mut cur));
                }
                raw.push(")".to_string());
            }
            '/' => {
                if !cur.is_empty() {
                    raw.push(std::mem::take(&mut cur));
                }
                raw.push("OR".to_string());
            }
            c if c.is_whitespace() => {
                if !cur.is_empty() {
                    raw.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        raw.push(cur);
    }

    // Merge `<id> WITH <exception>` into a single identifier token.
    let mut out = Vec::new();
    let mut i = 0;
    while i < raw.len() {
        match raw[i].as_str() {
            "(" => out.push(SpdxTok::LParen),
            ")" => out.push(SpdxTok::RParen),
            "AND" => out.push(SpdxTok::And),
            "OR" => out.push(SpdxTok::Or),
            id => {
                if i + 2 < raw.len() && raw[i + 1] == "WITH" {
                    out.push(SpdxTok::Ident(format!("{id} WITH {}", raw[i + 2])));
                    i += 2;
                } else {
                    out.push(SpdxTok::Ident(id.to_string()));
                }
            }
        }
        i += 1;
    }
    out
}

fn parse_spdx_or(
    toks: &[SpdxTok],
    pos: &mut usize,
    allowed: &BTreeSet<String>,
) -> Result<bool, ()> {
    let mut lhs = parse_spdx_and(toks, pos, allowed)?;
    while matches!(toks.get(*pos), Some(SpdxTok::Or)) {
        *pos += 1;
        let rhs = parse_spdx_and(toks, pos, allowed)?;
        lhs = lhs || rhs;
    }
    Ok(lhs)
}

fn parse_spdx_and(
    toks: &[SpdxTok],
    pos: &mut usize,
    allowed: &BTreeSet<String>,
) -> Result<bool, ()> {
    let mut lhs = parse_spdx_atom(toks, pos, allowed)?;
    while matches!(toks.get(*pos), Some(SpdxTok::And)) {
        *pos += 1;
        let rhs = parse_spdx_atom(toks, pos, allowed)?;
        lhs = lhs && rhs;
    }
    Ok(lhs)
}

fn parse_spdx_atom(
    toks: &[SpdxTok],
    pos: &mut usize,
    allowed: &BTreeSet<String>,
) -> Result<bool, ()> {
    match toks.get(*pos) {
        Some(SpdxTok::LParen) => {
            *pos += 1;
            let v = parse_spdx_or(toks, pos, allowed)?;
            if !matches!(toks.get(*pos), Some(SpdxTok::RParen)) {
                return Err(());
            }
            *pos += 1;
            Ok(v)
        }
        Some(SpdxTok::Ident(id)) => {
            *pos += 1;
            Ok(allowed.contains(id))
        }
        _ => Err(()),
    }
}

// ============================================================================
// Cargo metadata & Cargo.lock parsing
// ============================================================================

#[derive(Debug, Clone)]
pub struct DirectDep {
    pub name: String,
    pub kind: Option<String>,
    pub optional: bool,
}

#[derive(Debug, Clone)]
pub struct MetaPackage {
    pub id: String,
    pub name: String,
    pub version: String,
    pub source: Option<String>,
    pub checksum: Option<String>,
    pub license: Option<String>,
    pub license_file: Option<String>,
    pub manifest_path: String,
    pub links: Option<String>,
    pub has_build_script: bool,
    pub bin_targets: Vec<String>,
    pub dependencies: Vec<DirectDep>,
    pub declared_features: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone)]
pub struct ResolveEdge {
    pub pkg_id: String,
    pub name: String,
    pub kinds: Vec<Option<String>>, // None = normal, Some("build"), Some("dev")
}

#[derive(Debug, Clone)]
pub struct ResolveNode {
    pub id: String,
    pub features: Vec<String>,
    pub deps: Vec<ResolveEdge>,
}

#[derive(Debug, Clone)]
pub struct CargoMetadata {
    pub workspace_root: String,
    pub workspace_members: BTreeSet<String>,
    pub packages: BTreeMap<String, MetaPackage>,
    pub resolve_root: Option<String>,
    pub resolve_nodes: BTreeMap<String, ResolveNode>,
}

pub fn parse_cargo_metadata_json(
    src: &str,
    fixture_root: Option<&Path>,
) -> Result<CargoMetadata, String> {
    let expanded = if let Some(root) = fixture_root {
        let root_str = root.to_string_lossy();
        src.replace("${FIXTURE_ROOT}", &root_str)
    } else {
        src.to_string()
    };
    let val = parse_json(&expanded)?;
    let workspace_root = val
        .get("workspace_root")
        .and_then(JsonValue::as_str)
        .unwrap_or("")
        .to_string();

    let mut workspace_members = BTreeSet::new();
    if let Some(arr) = val.get("workspace_members").and_then(JsonValue::as_array) {
        for item in arr {
            if let Some(s) = item.as_str() {
                workspace_members.insert(s.to_string());
            }
        }
    }

    let mut packages = BTreeMap::new();
    let pkgs_arr = val
        .get("packages")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| "cargo metadata missing 'packages' array".to_string())?;

    for p in pkgs_arr {
        let id = p
            .get("id")
            .and_then(JsonValue::as_str)
            .ok_or_else(|| "cargo metadata package missing 'id'".to_string())?
            .to_string();
        let name = p
            .get("name")
            .and_then(JsonValue::as_str)
            .ok_or_else(|| format!("cargo metadata package '{id}' missing 'name'"))?
            .to_string();
        let version = p
            .get("version")
            .and_then(JsonValue::as_str)
            .ok_or_else(|| format!("cargo metadata package '{id}' missing 'version'"))?
            .to_string();
        let source = p.get("source").and_then(JsonValue::as_str).map(ToOwned::to_owned);
        let checksum = p
            .get("checksum")
            .and_then(JsonValue::as_str)
            .map(ToOwned::to_owned);
        let license = p.get("license").and_then(JsonValue::as_str).map(ToOwned::to_owned);
        let license_file = p
            .get("license_file")
            .and_then(JsonValue::as_str)
            .map(ToOwned::to_owned);
        let manifest_path = p
            .get("manifest_path")
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_string();
        let links = p.get("links").and_then(JsonValue::as_str).map(ToOwned::to_owned);

        let mut has_build_script = false;
        let mut bin_targets = Vec::new();
        if let Some(targets) = p.get("targets").and_then(JsonValue::as_array) {
            for t in targets {
                if let Some(kinds) = t.get("kind").and_then(JsonValue::as_array) {
                    for k in kinds {
                        match k.as_str() {
                            Some("custom-build") => has_build_script = true,
                            Some("bin") => {
                                if let Some(tn) = t.get("name").and_then(JsonValue::as_str) {
                                    bin_targets.push(tn.to_string());
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        let mut dependencies = Vec::new();
        if let Some(deps) = p.get("dependencies").and_then(JsonValue::as_array) {
            for d in deps {
                let d_name = d
                    .get("name")
                    .and_then(JsonValue::as_str)
                    .unwrap_or("")
                    .to_string();
                let kind = d.get("kind").and_then(JsonValue::as_str).map(ToOwned::to_owned);
                let optional = d.get("optional").and_then(JsonValue::as_bool).unwrap_or(false);
                dependencies.push(DirectDep {
                    name: d_name,
                    kind,
                    optional,
                });
            }
        }

        let mut declared_features = BTreeMap::new();
        if let Some(fobj) = p.get("features").and_then(JsonValue::as_object) {
            for (fk, fv) in fobj {
                let mut fdeps = Vec::new();
                if let Some(arr) = fv.as_array() {
                    for x in arr {
                        if let Some(s) = x.as_str() {
                            fdeps.push(s.to_string());
                        }
                    }
                }
                declared_features.insert(fk.clone(), fdeps);
            }
        }

        packages.insert(
            id.clone(),
            MetaPackage {
                id,
                name,
                version,
                source,
                checksum,
                license,
                license_file,
                manifest_path,
                links,
                has_build_script,
                bin_targets,
                dependencies,
                declared_features,
            },
        );
    }

    let mut resolve_root = None;
    let mut resolve_nodes = BTreeMap::new();
    if let Some(resolve) = val.get("resolve")
        && !matches!(resolve, JsonValue::Null)
    {
        resolve_root = resolve
            .get("root")
            .and_then(JsonValue::as_str)
            .map(ToOwned::to_owned);
        if let Some(nodes) = resolve.get("nodes").and_then(JsonValue::as_array) {
            for n in nodes {
                let nid = n
                    .get("id")
                    .and_then(JsonValue::as_str)
                    .ok_or_else(|| "resolve node missing 'id'".to_string())?
                    .to_string();
                let mut features = n
                    .get("features")
                    .and_then(JsonValue::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(JsonValue::as_str)
                            .map(ToOwned::to_owned)
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                features.sort();
                features.dedup();

                let mut deps = Vec::new();
                if let Some(d_arr) = n.get("deps").and_then(JsonValue::as_array) {
                    for d in d_arr {
                        let pkg_id = d
                            .get("pkg")
                            .and_then(JsonValue::as_str)
                            .unwrap_or("")
                            .to_string();
                        let dname = d
                            .get("name")
                            .and_then(JsonValue::as_str)
                            .unwrap_or("")
                            .to_string();
                        let mut kinds = Vec::new();
                        if let Some(dk_arr) = d.get("dep_kinds").and_then(JsonValue::as_array) {
                            if dk_arr.is_empty() {
                                kinds.push(None);
                            } else {
                                for dk in dk_arr {
                                    kinds.push(
                                        dk.get("kind")
                                            .and_then(JsonValue::as_str)
                                            .map(ToOwned::to_owned),
                                    );
                                }
                            }
                        } else {
                            kinds.push(None);
                        }
                        deps.push(ResolveEdge {
                            pkg_id,
                            name: dname,
                            kinds,
                        });
                    }
                } else if let Some(d_ids) = n.get("dependencies").and_then(JsonValue::as_array) {
                    for did in d_ids {
                        if let Some(s) = did.as_str() {
                            deps.push(ResolveEdge {
                                pkg_id: s.to_string(),
                                name: String::new(),
                                kinds: vec![None],
                            });
                        }
                    }
                }
                resolve_nodes.insert(
                    nid.clone(),
                    ResolveNode {
                        id: nid,
                        features,
                        deps,
                    },
                );
            }
        }
    }

    Ok(CargoMetadata {
        workspace_root,
        workspace_members,
        packages,
        resolve_root,
        resolve_nodes,
    })
}

/// Parses `Cargo.lock` `[[package]]` entries into a `(name, version, source) -> checksum` map.
pub fn parse_cargo_lock_checksums(src: &str) -> Result<BTreeMap<(String, String, String), String>, String> {
    let root = parse_toml(src)?;
    let mut map = BTreeMap::new();
    if let Some(arr) = root.get("package").and_then(TomlValue::as_array) {
        for item in arr {
            if let Some(t) = item.as_table() {
                let name = t.get("name").and_then(TomlValue::as_str).unwrap_or("");
                let version = t.get("version").and_then(TomlValue::as_str).unwrap_or("");
                let source = t.get("source").and_then(TomlValue::as_str).unwrap_or("");
                let checksum = t.get("checksum").and_then(TomlValue::as_str);
                if let Some(cs) = checksum
                    && !name.is_empty()
                    && !version.is_empty()
                    && !source.is_empty()
                {
                    map.insert(
                        (name.to_string(), version.to_string(), source.to_string()),
                        cs.to_string(),
                    );
                }
            }
        }
    }
    Ok(map)
}

// ============================================================================
// Diagnostics, Normalized Package Identity, and Report structures
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PackageIdentity {
    pub name: String,
    pub version: String,
    pub source: String,
    pub pin: String, // crates.io checksum, 40-hex git rev, or "workspace"
}

impl PackageIdentity {
    pub fn display(&self) -> String {
        if self.pin.is_empty() {
            format!("{}@{} ({})", self.name, self.version, self.source)
        } else {
            format!(
                "{}@{} ({} [{}])",
                self.name, self.version, self.source, self.pin
            )
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckDiagnostic {
    pub code: String,
    pub refusal_code: Option<String>,
    pub profile: Option<String>,
    pub process: Option<String>,
    pub package: Option<String>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedPackageEntry {
    pub identity: PackageIdentity,
    pub edge_classes: BTreeSet<String>,
    pub features: Vec<String>,
    pub covered_rider: bool,
    pub third_party_native: bool,
    pub native_reasons: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct CheckReport {
    pub profile_id: String,
    pub manifest_digest: Option<String>,
    pub profile_row_digest: Option<String>,
    pub resolved_graph_digest: String,
    pub lock_digest: Option<String>,
    pub diagnostics: Vec<CheckDiagnostic>,
    pub refusal_codes: BTreeSet<String>,
    pub normalized_inventory: Vec<NormalizedPackageEntry>,
}

impl CheckReport {
    pub fn passed(&self) -> bool {
        self.diagnostics.is_empty() && self.refusal_codes.is_empty()
    }

    pub fn exit_code(&self) -> u8 {
        if self.refusal_codes.contains(REFUSAL_SECOND_ASUPERSYNC_ID) {
            EXIT_REFUSAL_501
        } else if !self.diagnostics.is_empty() || !self.refusal_codes.is_empty() {
            1
        } else {
            0
        }
    }

    pub fn has_diagnostic(&self, code: &str) -> bool {
        self.diagnostics.iter().any(|d| d.code == code)
    }

    pub fn to_json_value(&self) -> JsonValue {
        let mut root = BTreeMap::new();
        root.insert(
            "verdict".to_string(),
            JsonValue::Str(if self.passed() { "PASS" } else { "FAIL" }.to_string()),
        );
        root.insert(
            "exit_code".to_string(),
            JsonValue::Number(self.exit_code().to_string()),
        );
        root.insert(
            "profile_id".to_string(),
            JsonValue::Str(self.profile_id.clone()),
        );
        root.insert(
            "manifest_digest".to_string(),
            match &self.manifest_digest {
                Some(d) => JsonValue::Str(d.clone()),
                None => JsonValue::Null,
            },
        );
        root.insert(
            "profile_row_digest".to_string(),
            match &self.profile_row_digest {
                Some(d) => JsonValue::Str(d.clone()),
                None => JsonValue::Null,
            },
        );
        root.insert(
            "resolved_graph_digest".to_string(),
            JsonValue::Str(self.resolved_graph_digest.clone()),
        );
        root.insert(
            "lock_digest".to_string(),
            match &self.lock_digest {
                Some(d) => JsonValue::Str(d.clone()),
                None => JsonValue::Null,
            },
        );
        root.insert(
            "refusal_codes".to_string(),
            JsonValue::Array(
                self.refusal_codes
                    .iter()
                    .map(|c| JsonValue::Str(c.clone()))
                    .collect(),
            ),
        );

        let diags = self
            .diagnostics
            .iter()
            .map(|d| {
                let mut m = BTreeMap::new();
                m.insert("code".to_string(), JsonValue::Str(d.code.clone()));
                m.insert(
                    "refusal_code".to_string(),
                    match &d.refusal_code {
                        Some(r) => JsonValue::Str(r.clone()),
                        None => JsonValue::Null,
                    },
                );
                m.insert(
                    "profile".to_string(),
                    match &d.profile {
                        Some(p) => JsonValue::Str(p.clone()),
                        None => JsonValue::Null,
                    },
                );
                m.insert(
                    "process".to_string(),
                    match &d.process {
                        Some(p) => JsonValue::Str(p.clone()),
                        None => JsonValue::Null,
                    },
                );
                m.insert(
                    "package".to_string(),
                    match &d.package {
                        Some(p) => JsonValue::Str(p.clone()),
                        None => JsonValue::Null,
                    },
                );
                m.insert("detail".to_string(), JsonValue::Str(d.detail.clone()));
                JsonValue::Object(m)
            })
            .collect();
        root.insert("diagnostics".to_string(), JsonValue::Array(diags));

        let inv = self
            .normalized_inventory
            .iter()
            .map(|e| {
                let mut m = BTreeMap::new();
                m.insert("name".to_string(), JsonValue::Str(e.identity.name.clone()));
                m.insert(
                    "version".to_string(),
                    JsonValue::Str(e.identity.version.clone()),
                );
                m.insert(
                    "source".to_string(),
                    JsonValue::Str(e.identity.source.clone()),
                );
                m.insert("pin".to_string(), JsonValue::Str(e.identity.pin.clone()));
                m.insert(
                    "edge_classes".to_string(),
                    JsonValue::Array(
                        e.edge_classes
                            .iter()
                            .map(|c| JsonValue::Str(c.clone()))
                            .collect(),
                    ),
                );
                m.insert(
                    "features".to_string(),
                    JsonValue::Array(e.features.iter().map(|f| JsonValue::Str(f.clone())).collect()),
                );
                m.insert(
                    "covered_rider".to_string(),
                    JsonValue::Bool(e.covered_rider),
                );
                m.insert(
                    "license_permission_granted".to_string(),
                    JsonValue::Bool(false),
                );
                m.insert(
                    "third_party_native".to_string(),
                    JsonValue::Bool(e.third_party_native),
                );
                m.insert(
                    "native_reasons".to_string(),
                    JsonValue::Array(
                        e.native_reasons
                            .iter()
                            .map(|r| JsonValue::Str(r.clone()))
                            .collect(),
                    ),
                );
                JsonValue::Object(m)
            })
            .collect();
        root.insert("normalized_inventory".to_string(), JsonValue::Array(inv));
        JsonValue::Object(root)
    }
}

// ============================================================================
// Core checking engine
// ============================================================================

/// Validates raw `Cargo.toml` manifests for source violations (`branch`, `tag`,
/// missing 40-hex `rev`, or local sibling `path = "../..."`).
pub fn check_raw_manifest_sources(
    manifest_toml: &str,
    manifest_label: &str,
    workspace_root: Option<&Path>,
    manifest_path: Option<&Path>,
    profile_id: Option<&str>,
    diagnostics: &mut Vec<CheckDiagnostic>,
) {
    let parsed = match parse_toml(manifest_toml) {
        Ok(t) => t,
        Err(e) => {
            diagnostics.push(CheckDiagnostic {
                code: "manifest_parse_error".to_string(),
                refusal_code: None,
                profile: profile_id.map(ToOwned::to_owned),
                process: None,
                package: Some(manifest_label.to_string()),
                detail: e,
            });
            return;
        }
    };

    let pkg_name = parsed
        .get("package")
        .and_then(TomlValue::as_table)
        .and_then(|p| p.get("name"))
        .and_then(TomlValue::as_str)
        .unwrap_or(manifest_label)
        .to_string();

    let mut dep_tables: Vec<(&str, &BTreeMap<String, TomlValue>)> = Vec::new();
    for section in ["dependencies", "build-dependencies", "dev-dependencies"] {
        if let Some(t) = parsed.get(section).and_then(TomlValue::as_table) {
            dep_tables.push((section, t));
        }
    }
    if let Some(target_tbl) = parsed.get("target").and_then(TomlValue::as_table) {
        for (_cfg, cfg_val) in target_tbl {
            if let Some(ct) = cfg_val.as_table() {
                for section in ["dependencies", "build-dependencies", "dev-dependencies"] {
                    if let Some(t) = ct.get(section).and_then(TomlValue::as_table) {
                        dep_tables.push((section, t));
                    }
                }
            }
        }
    }
    if let Some(ws) = parsed.get("workspace").and_then(TomlValue::as_table)
        && let Some(t) = ws.get("dependencies").and_then(TomlValue::as_table)
    {
        dep_tables.push(("workspace.dependencies", t));
    }

    for (section, table) in dep_tables {
        for (dep_key, dep_val) in table {
            let Some(dt) = dep_val.as_table() else {
                continue;
            };
            let dep_name = dt
                .get("package")
                .and_then(TomlValue::as_str)
                .unwrap_or(dep_key.as_str());

            // 1. Floating git source check: branch/tag or non-40-hex rev rejected.
            if let Some(git_url) = dt.get("git").and_then(TomlValue::as_str) {
                let has_branch = dt.contains_key("branch");
                let has_tag = dt.contains_key("tag");
                let rev = dt.get("rev").and_then(TomlValue::as_str);
                let valid_rev = rev.map(is_full_40_hex).unwrap_or(false);
                if has_branch || has_tag || !valid_rev {
                    diagnostics.push(CheckDiagnostic {
                        code: "floating_source".to_string(),
                        refusal_code: None,
                        profile: profile_id.map(ToOwned::to_owned),
                        process: None,
                        package: Some(dep_name.to_string()),
                        detail: format!(
                            "{pkg_name} [{section}] depends on '{dep_name}' via git '{git_url}' without an immutable 40-hex rev (branch={has_branch}, tag={has_tag}, rev={rev:?})"
                        ),
                    });
                }
            }

            // 2. Local sibling path check: path escaping workspace root (e.g. `../asupersync`).
            if let Some(path_str) = dt.get("path").and_then(TomlValue::as_str) {
                let escapes_workspace = path_escapes_workspace(path_str, manifest_path, workspace_root);
                if escapes_workspace {
                    diagnostics.push(CheckDiagnostic {
                        code: "local_sibling_path".to_string(),
                        refusal_code: None,
                        profile: profile_id.map(ToOwned::to_owned),
                        process: None,
                        package: Some(dep_name.to_string()),
                        detail: format!(
                            "{pkg_name} [{section}] depends on local sibling path '{path_str}' outside workspace root"
                        ),
                    });
                }
            }
        }
    }
}

fn path_escapes_workspace(
    dep_path: &str,
    manifest_path: Option<&Path>,
    workspace_root: Option<&Path>,
) -> bool {
    let p = Path::new(dep_path);
    if p.is_absolute() {
        if let Some(ws) = workspace_root {
            return !normalize_lexical(p).starts_with(normalize_lexical(ws));
        }
        return true;
    }
    if let (Some(mp), Some(ws)) = (manifest_path, workspace_root) {
        let base = mp.parent().unwrap_or(ws);
        let resolved = normalize_lexical(&base.join(p));
        let ws_norm = normalize_lexical(ws);
        return !resolved.starts_with(&ws_norm);
    }
    // Without concrete filesystem context (e.g. manifest snippet unit test),
    // any leading `..` targeting an external sibling like `../asupersync` is rejected
    // unless clearly an intra-workspace `../fpline-*` or `../xtask` sibling.
    let mut comps = p.components();
    if matches!(comps.next(), Some(std::path::Component::ParentDir)) {
        let rest = dep_path.trim_start_matches("../");
        if rest.starts_with("fpline-") || rest == "xtask" || rest.starts_with("crates/fpline-") {
            return false;
        }
        return true;
    }
    false
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub fn is_full_40_hex(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Checks whether a git source URL from `cargo metadata` carries an explicit `?rev=<40-hex>`
/// and no floating `branch=` or `tag=` query parameter.
pub fn parse_git_source_rev(source: &str) -> Result<(String, String), String> {
    let body = source
        .strip_prefix("git+")
        .ok_or_else(|| format!("not a git source: '{source}'"))?;
    let (before_frag, frag) = match body.split_once('#') {
        Some((a, b)) => (a, Some(b)),
        None => (body, None),
    };
    let (repo_url, query) = match before_frag.split_once('?') {
        Some((a, b)) => (a, Some(b)),
        None => (before_frag, None),
    };
    let Some(q) = query else {
        return Err(format!(
            "floating git source '{source}': missing explicit ?rev=<40-hex>"
        ));
    };
    let mut rev_param: Option<&str> = None;
    for pair in q.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        match k {
            "branch" | "tag" => {
                return Err(format!(
                    "floating git source '{source}': '{k}={v}' is forbidden; pin immutable 40-hex rev"
                ));
            }
            "rev" => rev_param = Some(v),
            _ => {}
        }
    }
    let Some(rev) = rev_param else {
        return Err(format!(
            "floating git source '{source}': missing rev= parameter"
        ));
    };
    if !is_full_40_hex(rev) {
        return Err(format!(
            "git source '{source}': rev '{rev}' is not a full 40-hex commit SHA"
        ));
    }
    if let Some(f) = frag
        && !f.is_empty()
        && is_full_40_hex(f)
        && f != rev
    {
        return Err(format!(
            "git source '{source}': locked fragment '{f}' disagrees with rev '{rev}'"
        ));
    }
    Ok((normalize_git_url(repo_url), rev.to_string()))
}

/// Verifies unmodified sibling rider text (`LICENSE:12-62` and `LICENSE:18-44`) by BLAKE3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiderCheckResult {
    NotRider,
    UnmodifiedRider,
    ModifiedRider,
}

pub fn verify_rider_license_text(text: &str) -> RiderCheckResult {
    let normalized = text.replace("\r\n", "\n");
    let mentions_rider = normalized.contains("ADDITIONAL RIDER / RESTRICTION")
        || normalized.contains("Restricted Parties")
        || normalized.contains("OpenAI/Anthropic Rider")
        || normalized.contains("OpenAI, L.L.C.")
        || normalized.contains("Anthropic, PBC");
    if !mentions_rider {
        return RiderCheckResult::NotRider;
    }

    // Check exact full file digest first (fast path).
    if blake3_hex(normalized.as_bytes()) == RIDER_FULL_LICENSE_BLAKE3 {
        return RiderCheckResult::UnmodifiedRider;
    }

    // Check exact rider block (L12-62) and core rider clauses (L18-44).
    let l12_ok = extract_inclusive_block(&normalized, RIDER_L12_START, RIDER_L62_END)
        .map(|blk| blake3_hex(blk.as_bytes()) == RIDER_L12_62_BLAKE3)
        .unwrap_or(false);
    let l18_ok = extract_inclusive_block(&normalized, RIDER_L18_START, RIDER_L44_END)
        .map(|blk| blake3_hex(blk.as_bytes()) == RIDER_L18_44_BLAKE3)
        .unwrap_or(false);

    if l12_ok && l18_ok {
        RiderCheckResult::UnmodifiedRider
    } else {
        RiderCheckResult::ModifiedRider
    }
}

fn extract_inclusive_block(text: &str, start_marker: &str, end_marker: &str) -> Option<String> {
    let start_idx = text.find(start_marker)?;
    let tail = &text[start_idx..];
    let end_rel = tail.find(end_marker)?;
    let end_idx = end_rel + end_marker.len();
    let mut block = tail[..end_idx].to_string();
    if !block.ends_with('\n') {
        block.push('\n');
    }
    Some(block)
}

/// Resolves a crate's §42.3 layer (checking an optional loaded budgets map first,
/// then the canonical built-in §42.3 table).
pub fn crate_layer<'a>(
    crate_name: &str,
    extra_layers: &'a BTreeMap<String, String>,
) -> Option<&'a str> {
    if let Some(l) = extra_layers.get(crate_name) {
        return Some(l.as_str());
    }
    for (name, layer) in CRATE_LAYERS {
        if *name == crate_name {
            return Some(*layer);
        }
    }
    None
}

/// Loads crate->layer mappings from `registries/budgets.toml` if available.
pub fn load_budget_layers(budgets_path: &Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let Ok(src) = fs::read_to_string(budgets_path) else {
        return map;
    };
    let Ok(root) = parse_toml(&src) else {
        return map;
    };
    if let Some(arr) = root.get("crate").and_then(TomlValue::as_array) {
        for item in arr {
            if let Some(t) = item.as_table()
                && let (Some(c), Some(l)) = (
                    t.get("crate").and_then(TomlValue::as_str),
                    t.get("layer").and_then(TomlValue::as_str),
                )
            {
                map.insert(c.to_string(), l.to_string());
            }
        }
    }
    map
}

// ============================================================================
// Rule L-3 (first-party half): Rust lexer for `#![feature]` and `unsafe`
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct L3Finding {
    pub crate_name: String,
    pub file: String,
    pub line: usize,
    pub kind: String, // "feature_attr" | "unsafe_code"
    pub item_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RustToken {
    kind: RustTokKind,
    line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum RustTokKind {
    Ident(String),
    Punct(char),
}

fn lex_rust_code(src: &str) -> Vec<RustToken> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut tokens = Vec::new();

    while i < len {
        let b = bytes[i];
        // Line comment
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Nested block comment
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            i += 2;
            let mut depth = 1usize;
            while i < len && depth > 0 {
                if bytes[i] == b'\n' {
                    line += 1;
                    i += 1;
                } else if bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'*' && i + 1 < len && bytes[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        // Raw string literal: r#"..."#, br#"..."#, cr#"..."#
        if let Some(after_prefix) = match_raw_string_prefix(bytes, i) {
            let (hash_count, quote_pos) = after_prefix;
            i = quote_pos + 1;
            while i < len {
                if bytes[i] == b'\n' {
                    line += 1;
                    i += 1;
                } else if bytes[i] == b'"' {
                    let mut h = 0usize;
                    while h < hash_count && i + 1 + h < len && bytes[i + 1 + h] == b'#' {
                        h += 1;
                    }
                    if h == hash_count {
                        i += 1 + hash_count;
                        break;
                    }
                    i += 1;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        // Normal / byte / c string literal
        if b == b'"'
            || ((b == b'b' || b == b'c') && i + 1 < len && bytes[i + 1] == b'"')
        {
            if b != b'"' {
                i += 1;
            }
            i += 1; // opening '"'
            while i < len {
                match bytes[i] {
                    b'\\' => {
                        i += 1;
                        if i < len {
                            if bytes[i] == b'\n' {
                                line += 1;
                            }
                            i += 1;
                        }
                    }
                    b'"' => {
                        i += 1;
                        break;
                    }
                    b'\n' => {
                        line += 1;
                        i += 1;
                    }
                    _ => i += 1,
                }
            }
            continue;
        }
        // Byte/char literal vs lifetime
        if b == b'\'' || (b == b'b' && i + 1 < len && bytes[i + 1] == b'\'') {
            let q = if b == b'b' { i + 1 } else { i };
            if let Some(end_pos) = match_char_literal(bytes, q) {
                i = end_pos;
                continue;
            }
            // Otherwise it is a lifetime (`'a`, `'static`): consume `'` and ident cleanly.
            i = q + 1;
            while i < len && is_ident_continue(bytes[i]) {
                i += 1;
            }
            continue;
        }
        // Newline / whitespace
        if b == b'\n' {
            line += 1;
            i += 1;
            continue;
        }
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        // Raw identifier `r#ident`
        if b == b'r'
            && i + 2 < len
            && bytes[i + 1] == b'#'
            && is_ident_start(bytes[i + 2])
        {
            let start = i;
            i += 2;
            while i < len && is_ident_continue(bytes[i]) {
                i += 1;
            }
            if let Ok(s) = std::str::from_utf8(&bytes[start..i]) {
                tokens.push(RustToken {
                    kind: RustTokKind::Ident(s.to_string()),
                    line,
                });
            }
            continue;
        }
        // Identifier
        if is_ident_start(b) {
            let start = i;
            i += 1;
            while i < len && is_ident_continue(bytes[i]) {
                i += 1;
            }
            if let Ok(s) = std::str::from_utf8(&bytes[start..i]) {
                tokens.push(RustToken {
                    kind: RustTokKind::Ident(s.to_string()),
                    line,
                });
            }
            continue;
        }
        // Punctuation
        tokens.push(RustToken {
            kind: RustTokKind::Punct(b as char),
            line,
        });
        i += 1;
    }

    tokens
}

fn match_raw_string_prefix(bytes: &[u8], i: usize) -> Option<(usize, usize)> {
    let len = bytes.len();
    let r_pos = if bytes[i] == b'r' {
        i
    } else if (bytes[i] == b'b' || bytes[i] == b'c') && i + 1 < len && bytes[i + 1] == b'r' {
        i + 1
    } else {
        return None;
    };
    let mut p = r_pos + 1;
    let mut hashes = 0usize;
    while p < len && bytes[p] == b'#' {
        hashes += 1;
        p += 1;
    }
    if p < len && bytes[p] == b'"' {
        Some((hashes, p))
    } else {
        None
    }
}

fn match_char_literal(bytes: &[u8], q: usize) -> Option<usize> {
    let len = bytes.len();
    if q + 2 >= len || bytes[q] != b'\'' {
        return None;
    }
    if bytes[q + 1] == b'\\' {
        // Escaped char literal: '\n', '\'', '\x7f', '\u{...}'
        let mut p = q + 2;
        while p < len && bytes[p] != b'\n' {
            if bytes[p] == b'\'' {
                return Some(p + 1);
            }
            p += 1;
        }
        None
    } else if bytes[q + 1] != b'\'' && bytes[q + 1] != b'\n' {
        // Decode one UTF-8 scalar and check for closing `'`
        let rest = std::str::from_utf8(&bytes[q + 1..]).ok()?;
        let ch = rest.chars().next()?;
        let close = q + 1 + ch.len_utf8();
        if close < len && bytes[close] == b'\'' {
            Some(close + 1)
        } else {
            None
        }
    } else {
        None
    }
}

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn is_ident_continue(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Scans Rust source code of a first-party `fpline-*` crate for `#![feature(...)]`
/// and `unsafe` usages. Returns findings that lack an explicit ADR exception.
pub fn scan_first_party_l3_source(
    crate_name: &str,
    file_label: &str,
    src: &str,
    adrs: &[String],
) -> Vec<L3Finding> {
    let tokens = lex_rust_code(src);
    let mut findings = Vec::new();
    let mut current_fn: Option<String> = None;

    for idx in 0..tokens.len() {
        // Track enclosing `fn <name>` for ADR function matching.
        if matches!(&tokens[idx].kind, RustTokKind::Ident(id) if id == "fn")
            && let Some(RustToken {
                kind: RustTokKind::Ident(fn_name),
                ..
            }) = tokens.get(idx + 1)
        {
            current_fn = Some(fn_name.clone());
        }

        // Detect `#![feature(...)]`
        if matches!(tokens[idx].kind, RustTokKind::Punct('#'))
            && matches!(
                tokens.get(idx + 1).map(|t| &t.kind),
                Some(RustTokKind::Punct('!'))
            )
            && matches!(
                tokens.get(idx + 2).map(|t| &t.kind),
                Some(RustTokKind::Punct('['))
            )
            && matches!(
                tokens.get(idx + 3).map(|t| &t.kind),
                Some(RustTokKind::Ident(id)) if id == "feature"
            )
            && matches!(
                tokens.get(idx + 4).map(|t| &t.kind),
                Some(RustTokKind::Punct('('))
            )
        {
            let feature_name = match tokens.get(idx + 5).map(|t| &t.kind) {
                Some(RustTokKind::Ident(f)) => Some(f.clone()),
                _ => None,
            };
            if !adr_authorizes_l3(adrs, crate_name, feature_name.as_deref()) {
                findings.push(L3Finding {
                    crate_name: crate_name.to_string(),
                    file: file_label.to_string(),
                    line: tokens[idx].line,
                    kind: "feature_attr".to_string(),
                    item_name: feature_name,
                });
            }
        }

        // Detect `unsafe` keyword (`unsafe {`, `unsafe fn`, `unsafe trait`, `unsafe impl`,
        // `unsafe extern`, or Edition 2024 `#[unsafe(...)]`).
        // Note: `unsafe_code` (as in `#![forbid(unsafe_code)]`) is a distinct identifier.
        if matches!(&tokens[idx].kind, RustTokKind::Ident(id) if id == "unsafe") {
            let target_fn = if matches!(
                tokens.get(idx + 1).map(|t| &t.kind),
                Some(RustTokKind::Ident(id)) if id == "fn"
            ) {
                match tokens.get(idx + 2).map(|t| &t.kind) {
                    Some(RustTokKind::Ident(fn_name)) => Some(fn_name.clone()),
                    _ => current_fn.clone(),
                }
            } else {
                current_fn.clone()
            };
            if !adr_authorizes_l3(adrs, crate_name, target_fn.as_deref()) {
                findings.push(L3Finding {
                    crate_name: crate_name.to_string(),
                    file: file_label.to_string(),
                    line: tokens[idx].line,
                    kind: "unsafe_code".to_string(),
                    item_name: target_fn,
                });
            }
        }
    }

    findings
}

/// An ADR under `docs/adr/` authorizes a specific L-3 exception only if it explicitly names:
/// 1. the `fpline-*` crate name,
/// 2. the specific function or feature name, and
/// 3. a proof test (`proof_test` / `proof test`).
fn adr_authorizes_l3(adrs: &[String], crate_name: &str, item_name: Option<&str>) -> bool {
    let Some(item) = item_name else {
        return false;
    };
    for doc in adrs {
        let lower = doc.to_ascii_lowercase();
        if doc.contains(crate_name)
            && doc.contains(item)
            && (lower.contains("proof_test") || lower.contains("proof test"))
        {
            return true;
        }
    }
    false
}

pub fn load_adrs(adr_dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(adr_dir) else {
        return out;
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("md"))
        .collect();
    paths.sort();
    for p in paths {
        if let Ok(text) = fs::read_to_string(&p) {
            out.push(text);
        }
    }
    out
}

pub fn scan_first_party_l3_dir(
    source_root: &Path,
    adr_dir: Option<&Path>,
    profile_id: Option<&str>,
    diagnostics: &mut Vec<CheckDiagnostic>,
) {
    let adrs = adr_dir.map(load_adrs).unwrap_or_default();
    let mut rs_files = Vec::new();
    collect_rs_files(source_root, &mut rs_files);
    rs_files.sort();
    for file in rs_files {
        let Some(crate_name) = infer_fpline_crate_name(&file) else {
            continue;
        };
        if let Ok(src) = fs::read_to_string(&file) {
            let label = file.to_string_lossy().to_string();
            for finding in scan_first_party_l3_source(&crate_name, &label, &src, &adrs) {
                let code = if finding.kind == "feature_attr" {
                    "first_party_feature"
                } else {
                    "first_party_unsafe"
                };
                diagnostics.push(CheckDiagnostic {
                    code: code.to_string(),
                    refusal_code: None,
                    profile: profile_id.map(ToOwned::to_owned),
                    process: None,
                    package: Some(finding.crate_name.clone()),
                    detail: format!(
                        "L-3 violation ({}) in {} ({}:{}, item={:?}) with no ADR naming function and proof test",
                        finding.kind, finding.crate_name, finding.file, finding.line, finding.item_name
                    ),
                });
            }
        }
    }
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if let Some(name) = p.file_name().and_then(|n| n.to_str())
                && (name == "target" || name == ".git")
            {
                continue;
            }
            collect_rs_files(&p, out);
        } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(p);
        }
    }
}

fn infer_fpline_crate_name(path: &Path) -> Option<String> {
    for comp in path.components() {
        if let std::path::Component::Normal(os) = comp
            && let Some(s) = os.to_str()
            && s.starts_with("fpline-")
        {
            return Some(s.to_string());
        }
    }
    None
}

// ============================================================================
// Full Profile & Dependency Closure Evaluation
// ============================================================================

#[derive(Debug, Clone)]
pub struct EvalOptions<'a> {
    pub profile: Option<&'a BuildProfile>,
    pub profiles_manifest: Option<&'a BuildProfilesManifest>,
    pub require_m0_pair: bool,
    pub workspace_union_flag: bool,
    pub satellite_mode: bool,
    pub lock_checksums: &'a BTreeMap<(String, String, String), String>,
    pub lock_digest: Option<String>,
    pub receipt: Option<&'a ProfileReceipt>,
    pub deny_policy: &'a DenyPolicy,
    pub extra_layers: &'a BTreeMap<String, String>,
    pub allow_missing_runtime: bool,
}

pub fn evaluate_profile_deps(meta: &CargoMetadata, opts: &EvalOptions<'_>) -> CheckReport {
    let mut diagnostics = Vec::new();
    let mut refusal_codes = BTreeSet::new();

    let profile_id = opts
        .profile
        .map(|p| p.id.clone())
        .unwrap_or_else(|| "workspace".to_string());

    // 1. Validate M0 manifest pair requirement & non-empty declared manifest.
    if let Some(pm) = opts.profiles_manifest {
        if pm.profiles.is_empty() {
            diagnostics.push(CheckDiagnostic {
                code: "empty_profile_manifest".to_string(),
                refusal_code: None,
                profile: Some(profile_id.clone()),
                process: None,
                package: None,
                detail: "build_profiles.toml has zero declared [[profile]] rows (schema-only scaffold cannot supply profile evidence)".to_string(),
            });
        }
        if opts.require_m0_pair {
            for req_id in ["m0", "m0-kill-fsql"] {
                if !pm.profiles.contains_key(req_id) {
                    diagnostics.push(CheckDiagnostic {
                        code: "missing_required_profile".to_string(),
                        refusal_code: None,
                        profile: Some(req_id.to_string()),
                        process: None,
                        package: None,
                        detail: format!(
                            "required M0 profile row '{req_id}' missing from build_profiles.toml"
                        ),
                    });
                }
            }
        }
    }

    // 2. Workspace-union rejection (A-04, BDF-008).
    if opts.workspace_union_flag {
        diagnostics.push(CheckDiagnostic {
            code: "workspace_union_invocation".to_string(),
            refusal_code: None,
            profile: Some(profile_id.clone()),
            process: None,
            package: None,
            detail: format!(
                "profile '{profile_id}': expected invocation_mode='isolated', observed 'workspace-union' (A-04 forbids workspace-union evidence)"
            ),
        });
    }

    // 3. Determine process roots and traverse each process in isolation.
    let is_satellite = opts.satellite_mode || opts.profile.map(BuildProfile::is_satellite).unwrap_or(false);
    let is_lab_profile = opts.profile.map(BuildProfile::is_lab_only).unwrap_or(false);
    let check_dev_edges = opts
        .profile
        .map(|p| p.allows_edge_class("dev"))
        .unwrap_or(false);

    // Map process_name -> (root_pkg_id, uses_runtime)
    let mut process_roots: Vec<(String, String, bool)> = Vec::new();
    if let Some(prof) = opts.profile {
        for bin in &prof.binaries {
            let spec = prof.process.get(bin);
            let pkg_name = spec.map(|s| s.package.as_str()).unwrap_or(bin.as_str());
            let uses_runtime = spec.map(|s| s.uses_runtime).unwrap_or(true);
            if let Some(pid) = find_root_package_id(meta, pkg_name, bin) {
                process_roots.push((bin.clone(), pid, uses_runtime));
            } else if !opts.allow_missing_runtime {
                diagnostics.push(CheckDiagnostic {
                    code: "missing_profile_binary_package".to_string(),
                    refusal_code: None,
                    profile: Some(prof.id.clone()),
                    process: Some(bin.clone()),
                    package: Some(pkg_name.to_string()),
                    detail: format!(
                        "profile '{}': binary '{bin}' (package '{pkg_name}') not found in resolved cargo metadata",
                        prof.id
                    ),
                });
            }
        }
    } else if let Some(root_id) = &meta.resolve_root {
        let name = meta
            .packages
            .get(root_id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "root".to_string());
        process_roots.push((name, root_id.clone(), false));
    } else {
        for wid in &meta.workspace_members {
            let name = meta
                .packages
                .get(wid)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| wid.clone());
            process_roots.push((name, wid.clone(), false));
        }
    }
    process_roots.sort();

    // Normalized package inventory aggregated across the evaluated profile's processes.
    let mut inventory_map: BTreeMap<PackageIdentity, NormalizedPackageEntry> = BTreeMap::new();

    // Track per-process checks.
    for (proc_name, root_pkg_id, uses_runtime) in &process_roots {
        let traversal = traverse_process_closure(meta, root_pkg_id, check_dev_edges, is_lab_profile, is_satellite);

        // Collect normalized identities for this process's checked closure.
        let mut asupersync_ids: BTreeSet<PackageIdentity> = BTreeSet::new();
        let mut fsqlite_ids: BTreeSet<PackageIdentity> = BTreeSet::new();
        let mut fnx_ids: BTreeSet<PackageIdentity> = BTreeSet::new();

        for (pkg_id, info) in &traversal.checked_packages {
            let Some(pkg) = meta.packages.get(pkg_id) else {
                continue;
            };
            let identity = build_package_identity(pkg, &meta.workspace_members, opts.lock_checksums);
            let node_features = meta
                .resolve_nodes
                .get(pkg_id)
                .map(|n| n.features.clone())
                .unwrap_or_default();

            // Record into normalized inventory.
            let (is_native, native_reasons) = classify_third_party_native(pkg, &meta.workspace_members);
            let entry = inventory_map
                .entry(identity.clone())
                .or_insert_with(|| NormalizedPackageEntry {
                    identity: identity.clone(),
                    edge_classes: BTreeSet::new(),
                    features: node_features.clone(),
                    covered_rider: false,
                    third_party_native: is_native,
                    native_reasons: native_reasons.clone(),
                });
            for ec in &info.edge_classes {
                entry.edge_classes.insert(ec.clone());
            }
            for f in &node_features {
                if !entry.features.contains(f) {
                    entry.features.push(f.clone());
                }
            }
            entry.features.sort();
            entry.features.dedup();

            // (1) Source policy check (crates.io + immutable 40-hex git rev only; no local sibling path).
            check_package_source(
                pkg,
                &meta.workspace_members,
                &meta.workspace_root,
                opts.deny_policy,
                is_satellite,
                &profile_id,
                proc_name,
                &mut diagnostics,
            );

            // (2) Licence and rider check.
            let is_rider = check_package_license(
                pkg,
                opts.deny_policy,
                &profile_id,
                proc_name,
                &mut diagnostics,
            );
            if is_rider {
                entry.covered_rider = true;
            }

            // (3) Unconditional L-4 & INT-AS-001 (c) ban check (normal & build edges, plus dev if profile checks dev).
            let lower_name = pkg.name.to_ascii_lowercase();
            if L4_UNCONDITIONAL_BANS.contains(&lower_name.as_str())
                || opts.deny_policy.denied_crates.contains(&lower_name)
            {
                let code = if lower_name == "smol" {
                    "smol_banned"
                } else {
                    "l4_banned_crate"
                };
                diagnostics.push(CheckDiagnostic {
                    code: code.to_string(),
                    refusal_code: None,
                    profile: Some(profile_id.clone()),
                    process: Some(proc_name.clone()),
                    package: Some(pkg.name.clone()),
                    detail: format!(
                        "banned crate '{}' ({}) reached in process '{}' via path {} (edges: {:?})",
                        pkg.name,
                        pkg.version,
                        proc_name,
                        info.first_path,
                        info.edge_classes
                    ),
                });
            }

            // (4) Direct-only bans (`chrono`, `time`) on production `fpline-*` crates.
            if pkg.name.starts_with("fpline-") {
                for dep in &pkg.dependencies {
                    let dep_is_dev = dep.kind.as_deref() == Some("dev");
                    if dep_is_dev && !check_dev_edges {
                        continue;
                    }
                    let d_lower = dep.name.to_ascii_lowercase();
                    if L4_DIRECT_ONLY_BANS.contains(&d_lower.as_str()) {
                        // Confirm this direct dep is actually active in the resolved graph (or non-optional).
                        let active_in_resolve = !dep.optional
                            || meta.resolve_nodes.get(pkg_id).is_some_and(|node| {
                                node.deps.iter().any(|e| {
                                    meta.packages
                                        .get(&e.pkg_id)
                                        .is_some_and(|p| p.name.eq_ignore_ascii_case(&dep.name))
                                })
                            });
                        if active_in_resolve {
                            diagnostics.push(CheckDiagnostic {
                                code: "chrono_or_time_direct".to_string(),
                                refusal_code: None,
                                profile: Some(profile_id.clone()),
                                process: Some(proc_name.clone()),
                                package: Some(pkg.name.clone()),
                                detail: format!(
                                    "L-4 direct-dependency ban: '{}' directly depends on '{}' (kind={:?})",
                                    pkg.name, dep.name, dep.kind
                                ),
                            });
                        }
                    }
                }
            }

            // (5) Layer-aware `rayon` ban: barred in K and E; allowed in T lab profile.
            if lower_name == "rayon" {
                let mut barred_ancestors = Vec::new();
                for anc_id in &info.ancestors {
                    if let Some(anc_pkg) = meta.packages.get(anc_id)
                        && let Some(layer) = crate_layer(&anc_pkg.name, opts.extra_layers)
                        && (layer == "K" || layer == "E")
                    {
                        barred_ancestors.push(format!("{} ({layer})", anc_pkg.name));
                    }
                }
                if !barred_ancestors.is_empty() {
                    barred_ancestors.sort();
                    barred_ancestors.dedup();
                    diagnostics.push(CheckDiagnostic {
                        code: "rayon_in_k_or_e".to_string(),
                        refusal_code: None,
                        profile: Some(profile_id.clone()),
                        process: Some(proc_name.clone()),
                        package: Some("rayon".to_string()),
                        detail: format!(
                            "L-4 layer ban: 'rayon' reached by K/E crate(s) [{}] in process '{}'",
                            barred_ancestors.join(", "),
                            proc_name
                        ),
                    });
                } else if !is_lab_profile {
                    // Check root layer too.
                    let root_layer = meta
                        .packages
                        .get(root_pkg_id)
                        .and_then(|p| crate_layer(&p.name, opts.extra_layers));
                    if root_layer != Some("T") {
                        diagnostics.push(CheckDiagnostic {
                            code: "rayon_outside_lab_profile".to_string(),
                            refusal_code: None,
                            profile: Some(profile_id.clone()),
                            process: Some(proc_name.clone()),
                            package: Some("rayon".to_string()),
                            detail: format!(
                                "L-4: 'rayon' in non-lab profile '{}' (root layer {:?})",
                                profile_id, root_layer
                            ),
                        });
                    }
                }
            }

            // (6) Satellite leakage into main process graph.
            if !is_satellite && SATELLITE_CRATES.contains(&pkg.name.as_str()) {
                diagnostics.push(CheckDiagnostic {
                    code: "satellite_in_main_graph".to_string(),
                    refusal_code: None,
                    profile: Some(profile_id.clone()),
                    process: Some(proc_name.clone()),
                    package: Some(pkg.name.clone()),
                    detail: format!(
                        "satellite crate '{}' must remain in its own process workspace, not linked into '{}'",
                        pkg.name, proc_name
                    ),
                });
            }

            // (7) Off-profile / accidental optional feature activations (A-08, §40.3).
            if (pkg.name == "ftui-runtime" || pkg.name == "ftui")
                && node_features.iter().any(|f| f == "asupersync-executor")
            {
                let explicitly_admitted = opts.profile.is_some_and(|prof| {
                    prof.features
                        .get(&pkg.name)
                        .is_some_and(|fs| fs.iter().any(|f| f == "asupersync-executor"))
                });
                if !explicitly_admitted {
                    diagnostics.push(CheckDiagnostic {
                        code: "unadmitted_feature_activation".to_string(),
                        refusal_code: None,
                        profile: Some(profile_id.clone()),
                        process: Some(proc_name.clone()),
                        package: Some(pkg.name.clone()),
                        detail: format!(
                            "A-08 / §40.3: off-profile optional feature '{}/asupersync-executor' activated in process '{}'",
                            pkg.name, proc_name
                        ),
                    });
                }
            }

            // Check declared workspace package feature admission against BuildProfile.
            if let Some(prof) = opts.profile
                && let Some(declared_feats) = prof.features.get(&pkg.name)
            {
                let allowed_closure = expand_declared_features(pkg, declared_feats);
                for active_f in &node_features {
                    if !allowed_closure.contains(active_f) {
                        diagnostics.push(CheckDiagnostic {
                            code: "unadmitted_feature_activation".to_string(),
                            refusal_code: None,
                            profile: Some(prof.id.clone()),
                            process: Some(proc_name.clone()),
                            package: Some(pkg.name.clone()),
                            detail: format!(
                                "profile '{}': package '{}' activated unadmitted feature '{}' (declared: {:?})",
                                prof.id, pkg.name, active_f, declared_feats
                            ),
                        });
                    }
                }
            }

            // Track INT-AS-001 (a) and (b) foundation identities.
            if pkg.name == "asupersync" {
                asupersync_ids.insert(identity.clone());
            } else if pkg.name == "fsqlite" {
                fsqlite_ids.insert(identity.clone());
            } else if pkg.name == "fnx" || pkg.name == "fnx-runtime" {
                fnx_ids.insert(identity.clone());
            }
        }

        // INT-AS-001 (a): One-package-id sentinel for `asupersync` -> FPLINE-REF-501 (exit 8).
        if asupersync_ids.len() > 1 {
            let rendered: Vec<String> = asupersync_ids.iter().map(PackageIdentity::display).collect();
            refusal_codes.insert(REFUSAL_SECOND_ASUPERSYNC_ID.to_string());
            diagnostics.push(CheckDiagnostic {
                code: "second_asupersync_id".to_string(),
                refusal_code: Some(REFUSAL_SECOND_ASUPERSYNC_ID.to_string()),
                profile: Some(profile_id.clone()),
                process: Some(proc_name.clone()),
                package: Some("asupersync".to_string()),
                detail: format!(
                    "{REFUSAL_SECOND_ASUPERSYNC_ID} ({REFUSAL_SECOND_ASUPERSYNC_TITLE}, exit {EXIT_REFUSAL_501}): process '{proc_name}' resolved {} distinct asupersync identities: [{}]",
                    asupersync_ids.len(),
                    rendered.join("; ")
                ),
            });
        } else if *uses_runtime && asupersync_ids.is_empty() && !opts.allow_missing_runtime {
            diagnostics.push(CheckDiagnostic {
                code: "missing_asupersync_runtime".to_string(),
                refusal_code: None,
                profile: Some(profile_id.clone()),
                process: Some(proc_name.clone()),
                package: Some("asupersync".to_string()),
                detail: format!(
                    "INT-AS-001 (a): process '{proc_name}' declares uses_runtime=true but resolved 0 asupersync identities"
                ),
            });
        }

        // INT-AS-001 (b): fsqlite & fnx uniqueness and lawful presence/absence.
        if fsqlite_ids.len() > 1 {
            let rendered: Vec<String> = fsqlite_ids.iter().map(PackageIdentity::display).collect();
            diagnostics.push(CheckDiagnostic {
                code: "duplicate_fsqlite_id".to_string(),
                refusal_code: None,
                profile: Some(profile_id.clone()),
                process: Some(proc_name.clone()),
                package: Some("fsqlite".to_string()),
                detail: format!(
                    "INT-AS-001 (b): process '{proc_name}' resolved {} distinct fsqlite identities: [{}]",
                    fsqlite_ids.len(),
                    rendered.join("; ")
                ),
            });
        }
        if fnx_ids.len() > 1 {
            let rendered: Vec<String> = fnx_ids.iter().map(PackageIdentity::display).collect();
            diagnostics.push(CheckDiagnostic {
                code: "duplicate_fnx_id".to_string(),
                refusal_code: None,
                profile: Some(profile_id.clone()),
                process: Some(proc_name.clone()),
                package: Some("fnx".to_string()),
                detail: format!(
                    "INT-AS-001 (b): process '{proc_name}' resolved {} distinct fnx identities: [{}]",
                    fnx_ids.len(),
                    rendered.join("; ")
                ),
            });
        }

        if let Some(prof) = opts.profile {
            let kill_fsql = prof.has_fallback("KILL-FSQL");
            let fsql_feature_declared = prof
                .features
                .values()
                .any(|fs| fs.iter().any(|f| f == "fsqlite" || f == "projection-fsqlite"));

            if kill_fsql && !fsqlite_ids.is_empty() {
                diagnostics.push(CheckDiagnostic {
                    code: "unlawful_fsqlite_on_kill_fsql".to_string(),
                    refusal_code: None,
                    profile: Some(prof.id.clone()),
                    process: Some(proc_name.clone()),
                    package: Some("fsqlite".to_string()),
                    detail: format!(
                        "INT-AS-001 (b): profile '{}' has KILL-FSQL active, so fsqlite must be absent",
                        prof.id
                    ),
                });
            } else if !fsql_feature_declared && !fsqlite_ids.is_empty() && !is_satellite {
                diagnostics.push(CheckDiagnostic {
                    code: "unadmitted_fsqlite_activation".to_string(),
                    refusal_code: None,
                    profile: Some(prof.id.clone()),
                    process: Some(proc_name.clone()),
                    package: Some("fsqlite".to_string()),
                    detail: format!(
                        "INT-AS-001 (b): fsqlite is present in process '{proc_name}' without a shipped feature declaring it in profile '{}'",
                        prof.id
                    ),
                });
            }

            let pre_fnx = matches!(prof.milestone.as_str(), "M0" | "M1" | "M2");
            if pre_fnx && !fnx_ids.is_empty() {
                diagnostics.push(CheckDiagnostic {
                    code: "pre_fnx_activation".to_string(),
                    refusal_code: None,
                    profile: Some(prof.id.clone()),
                    process: Some(proc_name.clone()),
                    package: Some("fnx".to_string()),
                    detail: format!(
                        "INT-AS-001 (b): fnx linked in {} profile '{}' before M3 admission",
                        prof.milestone, prof.id
                    ),
                });
            }
        }
    }

    // Build order-independent normalized inventory & resolved graph digest.
    let normalized_inventory: Vec<NormalizedPackageEntry> = inventory_map.into_values().collect();
    let resolved_graph_digest = compute_inventory_digest(&normalized_inventory);

    let manifest_digest = opts.profiles_manifest.map(|m| m.canonical_digest.clone());
    let profile_row_digest = opts.profile.map(BuildProfile::row_digest);

    // 4. Verify ProfileReceipt binding (BDF-008: manifest, row, resolved graph, lock, isolated mode).
    if let Some(receipt) = opts.receipt {
        verify_profile_receipt(
            receipt,
            &profile_id,
            opts.profile,
            manifest_digest.as_deref(),
            profile_row_digest.as_deref(),
            &resolved_graph_digest,
            opts.lock_digest.as_deref(),
            &mut diagnostics,
        );
    }

    CheckReport {
        profile_id,
        manifest_digest,
        profile_row_digest,
        resolved_graph_digest,
        lock_digest: opts.lock_digest.clone(),
        diagnostics,
        refusal_codes,
        normalized_inventory,
    }
}

fn find_root_package_id(meta: &CargoMetadata, pkg_name: &str, bin_name: &str) -> Option<String> {
    // Prefer exact workspace package name match, then bin target match.
    for (id, pkg) in &meta.packages {
        if pkg.name == pkg_name && meta.workspace_members.contains(id) {
            return Some(id.clone());
        }
    }
    for (id, pkg) in &meta.packages {
        if pkg.name == pkg_name {
            return Some(id.clone());
        }
    }
    for (id, pkg) in &meta.packages {
        if pkg.bin_targets.iter().any(|b| b == bin_name) {
            return Some(id.clone());
        }
    }
    None
}

struct ClosureTraversal {
    checked_packages: BTreeMap<String, PackageReachInfo>,
}

struct PackageReachInfo {
    edge_classes: BTreeSet<String>,
    first_path: String,
    ancestors: BTreeSet<String>,
}

fn traverse_process_closure(
    meta: &CargoMetadata,
    root_id: &str,
    include_dev: bool,
    is_lab_profile: bool,
    is_satellite: bool,
) -> ClosureTraversal {
    let mut checked: BTreeMap<String, PackageReachInfo> = BTreeMap::new();
    let mut queue: VecDeque<(String, String, BTreeSet<String>)> = VecDeque::new();

    let root_name = meta
        .packages
        .get(root_id)
        .map(|p| p.name.clone())
        .unwrap_or_else(|| root_id.to_string());

    let mut root_edges = BTreeSet::new();
    if is_satellite {
        root_edges.insert("separate-process".to_string());
    } else if is_lab_profile {
        root_edges.insert("lab-only".to_string());
    } else {
        root_edges.insert("normal".to_string());
    }
    checked.insert(
        root_id.to_string(),
        PackageReachInfo {
            edge_classes: root_edges,
            first_path: root_name.clone(),
            ancestors: BTreeSet::new(),
        },
    );
    let mut initial_anc = BTreeSet::new();
    initial_anc.insert(root_id.to_string());
    queue.push_back((root_id.to_string(), root_name, initial_anc));

    while let Some((cur_id, cur_path, cur_anc)) = queue.pop_front() {
        let Some(node) = meta.resolve_nodes.get(&cur_id) else {
            continue;
        };
        // Sort edges deterministically so traversal path diagnostics are order-independent!
        let mut sorted_deps = node.deps.clone();
        sorted_deps.sort_by(|a, b| a.pkg_id.cmp(&b.pkg_id));

        for edge in sorted_deps {
            let mut active_classes = BTreeSet::new();
            for k in &edge.kinds {
                match k.as_deref() {
                    None => {
                        active_classes.insert("normal".to_string());
                    }
                    Some("build") => {
                        active_classes.insert("build".to_string());
                    }
                    Some("dev") => {
                        if include_dev {
                            active_classes.insert("dev".to_string());
                        }
                    }
                    Some(other) => {
                        active_classes.insert(other.to_string());
                    }
                }
            }
            if active_classes.is_empty() {
                continue;
            }
            let target_name = meta
                .packages
                .get(&edge.pkg_id)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| {
                    if !edge.name.is_empty() {
                        edge.name.clone()
                    } else {
                        edge.pkg_id.clone()
                    }
                });
            let edge_label = if active_classes.contains("build") && !active_classes.contains("normal")
            {
                "build"
            } else if active_classes.contains("dev") && !active_classes.contains("normal") {
                "dev"
            } else {
                "normal"
            };
            let next_path = format!("{cur_path} --({edge_label})--> {target_name}");

            let mut next_anc = cur_anc.clone();
            next_anc.insert(node.id.clone());

            let needs_requeue = match checked.get_mut(&edge.pkg_id) {
                Some(existing) => {
                    let prev_ec_len = existing.edge_classes.len();
                    let prev_anc_len = existing.ancestors.len();
                    for c in &active_classes {
                        existing.edge_classes.insert(c.clone());
                    }
                    for a in &next_anc {
                        existing.ancestors.insert(a.clone());
                    }
                    existing.edge_classes.len() > prev_ec_len
                        || existing.ancestors.len() > prev_anc_len
                }
                None => {
                    checked.insert(
                        edge.pkg_id.clone(),
                        PackageReachInfo {
                            edge_classes: active_classes,
                            first_path: next_path.clone(),
                            ancestors: next_anc.clone(),
                        },
                    );
                    true
                }
            };

            if needs_requeue {
                let mut child_anc = next_anc;
                child_anc.insert(edge.pkg_id.clone());
                queue.push_back((edge.pkg_id.clone(), next_path, child_anc));
            }
        }
    }

    ClosureTraversal {
        checked_packages: checked,
    }
}

fn build_package_identity(
    pkg: &MetaPackage,
    workspace_members: &BTreeSet<String>,
    lock_checksums: &BTreeMap<(String, String, String), String>,
) -> PackageIdentity {
    match &pkg.source {
        None => PackageIdentity {
            name: pkg.name.clone(),
            version: pkg.version.clone(),
            source: if workspace_members.contains(&pkg.id) {
                "workspace".to_string()
            } else {
                format!("path:{}", pkg.manifest_path)
            },
            pin: if workspace_members.contains(&pkg.id) {
                "workspace".to_string()
            } else {
                "local-path".to_string()
            },
        },
        Some(src) if src.starts_with("registry+") => {
            let checksum = pkg
                .checksum
                .clone()
                .or_else(|| {
                    lock_checksums
                        .get(&(pkg.name.clone(), pkg.version.clone(), src.clone()))
                        .cloned()
                })
                .unwrap_or_default();
            PackageIdentity {
                name: pkg.name.clone(),
                version: pkg.version.clone(),
                source: src.clone(),
                pin: checksum,
            }
        }
        Some(src) if src.starts_with("git+") => {
            let pin = parse_git_source_rev(src)
                .map(|(_, rev)| rev)
                .unwrap_or_else(|_| {
                    src.split('#')
                        .nth(1)
                        .unwrap_or("unpinned")
                        .to_string()
                });
            PackageIdentity {
                name: pkg.name.clone(),
                version: pkg.version.clone(),
                source: src.clone(),
                pin,
            }
        }
        Some(src) => PackageIdentity {
            name: pkg.name.clone(),
            version: pkg.version.clone(),
            source: src.clone(),
            pin: String::new(),
        },
    }
}

fn classify_third_party_native(
    pkg: &MetaPackage,
    workspace_members: &BTreeSet<String>,
) -> (bool, Vec<String>) {
    if workspace_members.contains(&pkg.id) || pkg.name.starts_with("fpline-") || pkg.name == "xtask" {
        return (false, Vec::new());
    }
    let mut reasons = Vec::new();
    if let Some(links) = &pkg.links {
        reasons.push(format!("links={links}"));
    }
    if pkg.name.ends_with("-sys") {
        reasons.push("sys-crate".to_string());
    }
    if pkg.has_build_script {
        reasons.push("custom-build".to_string());
    }
    if pkg.name == "ring" {
        reasons.push("admitted-native-tls-ring:OPEN-SUB-15".to_string());
    }
    reasons.sort();
    reasons.dedup();
    (!reasons.is_empty(), reasons)
}

#[allow(clippy::too_many_arguments)]
fn check_package_source(
    pkg: &MetaPackage,
    workspace_members: &BTreeSet<String>,
    workspace_root: &str,
    deny_policy: &DenyPolicy,
    is_satellite: bool,
    profile_id: &str,
    proc_name: &str,
    diagnostics: &mut Vec<CheckDiagnostic>,
) {
    match &pkg.source {
        None => {
            let in_ws = workspace_members.contains(&pkg.id);
            let path_inside_ws = if workspace_root.is_empty() || pkg.manifest_path.is_empty() {
                in_ws
            } else {
                let mp = normalize_lexical(Path::new(&pkg.manifest_path));
                let ws = normalize_lexical(Path::new(workspace_root));
                mp.starts_with(&ws)
            };
            if !in_ws || !path_inside_ws || pkg.manifest_path.contains("/../") {
                diagnostics.push(CheckDiagnostic {
                    code: "local_sibling_path".to_string(),
                    refusal_code: None,
                    profile: Some(profile_id.to_string()),
                    process: Some(proc_name.to_string()),
                    package: Some(pkg.name.clone()),
                    detail: format!(
                        "local path dependency '{}' outside workspace root (manifest_path='{}', workspace_root='{}')",
                        pkg.name, pkg.manifest_path, workspace_root
                    ),
                });
            }
        }
        Some(src) if src.starts_with("registry+") => {
            let reg = src
                .strip_prefix("registry+")
                .unwrap_or(src)
                .trim_end_matches('/');
            if !deny_policy.allow_registries.contains(reg) {
                diagnostics.push(CheckDiagnostic {
                    code: "unapproved_registry".to_string(),
                    refusal_code: None,
                    profile: Some(profile_id.to_string()),
                    process: Some(proc_name.to_string()),
                    package: Some(pkg.name.clone()),
                    detail: format!(
                        "package '{}' uses unapproved registry '{reg}'",
                        pkg.name
                    ),
                });
            }
        }
        Some(src) if src.starts_with("git+") => match parse_git_source_rev(src) {
            Err(reason) => {
                diagnostics.push(CheckDiagnostic {
                    code: "floating_source".to_string(),
                    refusal_code: None,
                    profile: Some(profile_id.to_string()),
                    process: Some(proc_name.to_string()),
                    package: Some(pkg.name.clone()),
                    detail: format!("package '{}': {reason}", pkg.name),
                });
            }
            Ok((repo_url, _rev)) => {
                if !is_satellite && !deny_policy.allow_git.contains(&repo_url) {
                    diagnostics.push(CheckDiagnostic {
                        code: "unapproved_git_repo".to_string(),
                        refusal_code: None,
                        profile: Some(profile_id.to_string()),
                        process: Some(proc_name.to_string()),
                        package: Some(pkg.name.clone()),
                        detail: format!(
                            "package '{}' uses git repo '{repo_url}' not in deny.toml [sources].allow-git",
                            pkg.name
                        ),
                    });
                }
            }
        },
        Some(other) => {
            diagnostics.push(CheckDiagnostic {
                code: "unapproved_source".to_string(),
                refusal_code: None,
                profile: Some(profile_id.to_string()),
                process: Some(proc_name.to_string()),
                package: Some(pkg.name.clone()),
                detail: format!("package '{}' has unsupported source '{other}'", pkg.name),
            });
        }
    }
}

/// Checks SPDX licence and/or rider `LICENSE` file. Returns `true` when the package
/// carries the unmodified OpenAI/Anthropic rider.
fn check_package_license(
    pkg: &MetaPackage,
    deny_policy: &DenyPolicy,
    profile_id: &str,
    proc_name: &str,
    diagnostics: &mut Vec<CheckDiagnostic>,
) -> bool {
    if let Some(expr) = &pkg.license
        && !expr.trim().is_empty()
    {
        if spdx_expression_allowed(expr, &deny_policy.allowed_licenses) {
            return expr == RIDER_LICENSE_REF;
        }
        diagnostics.push(CheckDiagnostic {
            code: "unapproved_licence".to_string(),
            refusal_code: None,
            profile: Some(profile_id.to_string()),
            process: Some(proc_name.to_string()),
            package: Some(pkg.name.clone()),
            detail: format!(
                "package '{}' has unapproved SPDX licence expression '{expr}'",
                pkg.name
            ),
        });
        return false;
    }

    if let Some(lic_file) = &pkg.license_file {
        let resolved_path = resolve_license_file_path(&pkg.manifest_path, lic_file);
        match fs::read_to_string(&resolved_path) {
            Ok(text) => match verify_rider_license_text(&text) {
                RiderCheckResult::UnmodifiedRider => {
                    if !deny_policy.allowed_licenses.contains(RIDER_LICENSE_REF) {
                        diagnostics.push(CheckDiagnostic {
                            code: "unapproved_licence".to_string(),
                            refusal_code: None,
                            profile: Some(profile_id.to_string()),
                            process: Some(proc_name.to_string()),
                            package: Some(pkg.name.clone()),
                            detail: format!(
                                "package '{}' carries rider licence but '{RIDER_LICENSE_REF}' is not in deny.toml [licenses].allow",
                                pkg.name
                            ),
                        });
                    }
                    return true;
                }
                RiderCheckResult::ModifiedRider => {
                    diagnostics.push(CheckDiagnostic {
                        code: "modified_rider_text".to_string(),
                        refusal_code: None,
                        profile: Some(profile_id.to_string()),
                        process: Some(proc_name.to_string()),
                        package: Some(pkg.name.clone()),
                        detail: format!(
                            "package '{}' carries modified OpenAI/Anthropic rider text in '{}' (must match unmodified frankensim/LICENSE:18-44 BLAKE3 {RIDER_L18_44_BLAKE3})",
                            pkg.name,
                            resolved_path.display()
                        ),
                    });
                    return false;
                }
                RiderCheckResult::NotRider => {
                    diagnostics.push(CheckDiagnostic {
                        code: "unapproved_licence".to_string(),
                        refusal_code: None,
                        profile: Some(profile_id.to_string()),
                        process: Some(proc_name.to_string()),
                        package: Some(pkg.name.clone()),
                        detail: format!(
                            "package '{}' uses custom license_file '{}' without approved SPDX expression or unmodified rider",
                            pkg.name,
                            resolved_path.display()
                        ),
                    });
                    return false;
                }
            },
            Err(e) => {
                diagnostics.push(CheckDiagnostic {
                    code: "unreadable_license_file".to_string(),
                    refusal_code: None,
                    profile: Some(profile_id.to_string()),
                    process: Some(proc_name.to_string()),
                    package: Some(pkg.name.clone()),
                    detail: format!(
                        "package '{}' license_file '{}' could not be read: {e}",
                        pkg.name,
                        resolved_path.display()
                    ),
                });
                return false;
            }
        }
    }

    diagnostics.push(CheckDiagnostic {
        code: "unapproved_licence".to_string(),
        refusal_code: None,
        profile: Some(profile_id.to_string()),
        process: Some(proc_name.to_string()),
        package: Some(pkg.name.clone()),
        detail: format!(
            "package '{}' specifies neither an approved SPDX 'license' nor an admitted 'license_file'",
            pkg.name
        ),
    });
    false
}

fn resolve_license_file_path(manifest_path: &str, lic_file: &str) -> PathBuf {
    let lf = Path::new(lic_file);
    if lf.is_absolute() {
        return lf.to_path_buf();
    }
    let mp = Path::new(manifest_path);
    let base = mp.parent().unwrap_or_else(|| Path::new("."));
    base.join(lf)
}

fn expand_declared_features(pkg: &MetaPackage, declared: &[String]) -> BTreeSet<String> {
    let mut allowed = BTreeSet::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    for f in declared {
        if allowed.insert(f.clone()) {
            queue.push_back(f.clone());
        }
    }
    while let Some(cur) = queue.pop_front() {
        if let Some(implied) = pkg.declared_features.get(&cur) {
            for target in implied {
                // Only intra-package feature names (ignore `dep:foo` or `crate/feat`).
                if !target.contains(':') && !target.contains('/') && allowed.insert(target.clone())
                {
                    queue.push_back(target.clone());
                }
            }
        }
    }
    allowed
}

pub fn compute_inventory_digest(inventory: &[NormalizedPackageEntry]) -> String {
    let mut entries: Vec<&NormalizedPackageEntry> = inventory.iter().collect();
    entries.sort_by(|a, b| a.identity.cmp(&b.identity));

    let items = entries
        .into_iter()
        .map(|e| {
            let mut m = BTreeMap::new();
            m.insert(
                "edge_classes".to_string(),
                JsonValue::Array(
                    e.edge_classes
                        .iter()
                        .map(|c| JsonValue::Str(c.clone()))
                        .collect(),
                ),
            );
            let mut sorted_feats = e.features.clone();
            sorted_feats.sort();
            sorted_feats.dedup();
            m.insert(
                "features".to_string(),
                JsonValue::Array(sorted_feats.into_iter().map(JsonValue::Str).collect()),
            );
            m.insert("name".to_string(), JsonValue::Str(e.identity.name.clone()));
            m.insert("pin".to_string(), JsonValue::Str(e.identity.pin.clone()));
            m.insert(
                "source".to_string(),
                JsonValue::Str(e.identity.source.clone()),
            );
            m.insert(
                "version".to_string(),
                JsonValue::Str(e.identity.version.clone()),
            );
            JsonValue::Object(m)
        })
        .collect();
    blake3_digest(JsonValue::Array(items).to_canonical_json().as_bytes())
}

#[allow(clippy::too_many_arguments)]
fn verify_profile_receipt(
    receipt: &ProfileReceipt,
    profile_id: &str,
    profile: Option<&BuildProfile>,
    expected_manifest_digest: Option<&str>,
    expected_row_digest: Option<&str>,
    observed_graph_digest: &str,
    expected_lock_digest: Option<&str>,
    diagnostics: &mut Vec<CheckDiagnostic>,
) {
    if receipt.profile_id != profile_id {
        diagnostics.push(CheckDiagnostic {
            code: "receipt_profile_mismatch".to_string(),
            refusal_code: None,
            profile: Some(profile_id.to_string()),
            process: None,
            package: None,
            detail: format!(
                "profile '{profile_id}': receipt profile_id mismatch (expected='{profile_id}', observed='{}')",
                receipt.profile_id
            ),
        });
    }

    if receipt.invocation_mode != "isolated"
        || receipt
            .cargo_argv
            .iter()
            .any(|a| a == "--workspace" || a == "--all")
    {
        diagnostics.push(CheckDiagnostic {
            code: "workspace_union_invocation".to_string(),
            refusal_code: None,
            profile: Some(profile_id.to_string()),
            process: None,
            package: None,
            detail: format!(
                "profile '{profile_id}': expected invocation_mode='isolated' without --workspace, observed mode='{}' argv={:?}",
                receipt.invocation_mode, receipt.cargo_argv
            ),
        });
    }

    if let Some(exp_m) = expected_manifest_digest
        && receipt.manifest_digest != exp_m
    {
        diagnostics.push(CheckDiagnostic {
            code: "manifest_digest_mismatch".to_string(),
            refusal_code: None,
            profile: Some(profile_id.to_string()),
            process: None,
            package: None,
            detail: format!(
                "profile '{profile_id}': manifest_digest mismatch (expected='{exp_m}', observed='{}')",
                receipt.manifest_digest
            ),
        });
    }

    if let Some(exp_r) = expected_row_digest
        && receipt.profile_row_digest != exp_r
    {
        diagnostics.push(CheckDiagnostic {
            code: "profile_row_digest_mismatch".to_string(),
            refusal_code: None,
            profile: Some(profile_id.to_string()),
            process: None,
            package: None,
            detail: format!(
                "profile '{profile_id}': profile_row_digest mismatch (expected='{exp_r}', observed='{}')",
                receipt.profile_row_digest
            ),
        });
    }

    if receipt.resolved_graph_digest != observed_graph_digest {
        diagnostics.push(CheckDiagnostic {
            code: "resolved_graph_digest_mismatch".to_string(),
            refusal_code: None,
            profile: Some(profile_id.to_string()),
            process: None,
            package: None,
            detail: format!(
                "profile '{profile_id}': resolved_graph_digest mismatch (expected='{}', observed='{observed_graph_digest}')",
                receipt.resolved_graph_digest
            ),
        });
    }

    if let Some(exp_l) = expected_lock_digest
        && receipt.lock_digest != exp_l
    {
        diagnostics.push(CheckDiagnostic {
            code: "lock_digest_mismatch".to_string(),
            refusal_code: None,
            profile: Some(profile_id.to_string()),
            process: None,
            package: None,
            detail: format!(
                "profile '{profile_id}': lock_digest mismatch (expected='{exp_l}', observed='{}')",
                receipt.lock_digest
            ),
        });
    }

    if let Some(prof) = profile
        && !receipt.declared_features.is_empty()
    {
        let mut prof_norm: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (pkg, fs) in &prof.features {
            let mut s = fs.clone();
            s.sort();
            s.dedup();
            prof_norm.insert(pkg.clone(), s);
        }
        if prof_norm != receipt.declared_features {
            diagnostics.push(CheckDiagnostic {
                code: "declared_features_drift".to_string(),
                refusal_code: None,
                profile: Some(profile_id.to_string()),
                process: None,
                package: None,
                detail: format!(
                    "profile '{profile_id}': declared features changed while retaining old receipt (expected={prof_norm:?}, observed={:?})",
                    receipt.declared_features
                ),
            });
        }
    }
}

/// Validates that `deny.toml` itself complies with BD-004's static policy baseline.
pub fn validate_deny_policy_baseline(policy: &DenyPolicy, diagnostics: &mut Vec<CheckDiagnostic>) {
    if !policy.allowed_licenses.contains(RIDER_LICENSE_REF) {
        diagnostics.push(CheckDiagnostic {
            code: "deny_policy_missing_rider".to_string(),
            refusal_code: None,
            profile: None,
            process: None,
            package: None,
            detail: format!(
                "deny.toml [licenses].allow must include '{RIDER_LICENSE_REF}'"
            ),
        });
    }
    if policy.unknown_registry != "deny" {
        diagnostics.push(CheckDiagnostic {
            code: "deny_policy_weak_registry".to_string(),
            refusal_code: None,
            profile: None,
            process: None,
            package: None,
            detail: format!(
                "deny.toml [sources].unknown-registry must be 'deny' (found '{}')",
                policy.unknown_registry
            ),
        });
    }
    if policy.unknown_git != "deny" {
        diagnostics.push(CheckDiagnostic {
            code: "deny_policy_weak_git".to_string(),
            refusal_code: None,
            profile: None,
            process: None,
            package: None,
            detail: format!(
                "deny.toml [sources].unknown-git must be 'deny' (found '{}')",
                policy.unknown_git
            ),
        });
    }
    if policy.required_git_spec.as_deref() != Some("rev") {
        diagnostics.push(CheckDiagnostic {
            code: "deny_policy_weak_git_spec".to_string(),
            refusal_code: None,
            profile: None,
            process: None,
            package: None,
            detail: format!(
                "deny.toml [sources].required-git-spec must be 'rev' (found {:?})",
                policy.required_git_spec
            ),
        });
    }
    for required_clarify in ["xtask", "asupersync", "fsqlite"] {
        if !policy.clarified_rider_crates.contains(required_clarify) {
            diagnostics.push(CheckDiagnostic {
                code: "deny_policy_missing_rider_clarify".to_string(),
                refusal_code: None,
                profile: None,
                process: None,
                package: Some(required_clarify.to_string()),
                detail: format!(
                    "deny.toml [[licenses.clarify]] must pin '{required_clarify}' to '{RIDER_LICENSE_REF}' with hash 0x{RIDER_CARGO_DENY_HASH:08x}"
                ),
            });
        }
    }
    for banned in L4_UNCONDITIONAL_BANS {
        if !policy.denied_crates.contains(*banned) {
            diagnostics.push(CheckDiagnostic {
                code: "deny_policy_missing_ban".to_string(),
                refusal_code: None,
                profile: None,
                process: None,
                package: Some((*banned).to_string()),
                detail: format!(
                    "deny.toml [bans].deny is missing required L-4 / INT-AS-001 (c) ban '{banned}'"
                ),
            });
        }
    }
}

// ============================================================================
// Fixture verification harness (`--verify-fixtures <dir>`)
// ============================================================================

#[derive(Debug, Clone)]
pub struct FixtureCheckSummary {
    pub total_files_pinned: usize,
    pub total_cases: usize,
    pub failures: Vec<String>,
}

pub fn verify_fixture_suite(
    fixture_dir: &Path,
    deny_path: &Path,
) -> Result<FixtureCheckSummary, String> {
    let manifest_path = fixture_dir.join("manifest.json");
    let manifest_src = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("failed to read {}: {e}", manifest_path.display()))?;
    let manifest = parse_json(&manifest_src)?;

    let repo_root = match deny_path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let deny_src = fs::read_to_string(deny_path)
        .map_err(|e| format!("failed to read {}: {e}", deny_path.display()))?;
    let deny_policy = parse_deny_toml(&deny_src)?;
    let extra_layers = load_budget_layers(&repo_root.join("registries/budgets.toml"));

    let mut failures = Vec::new();
    let mut total_files_pinned = 0usize;

    // 1. Verify every pinned file BLAKE3 digest.
    let files_obj = manifest
        .get("pinned_files")
        .and_then(JsonValue::as_object)
        .ok_or_else(|| "fixture manifest missing 'pinned_files' object".to_string())?;
    for (rel_path, expected_val) in files_obj {
        total_files_pinned += 1;
        let expected = expected_val
            .as_str()
            .ok_or_else(|| format!("pinned_files['{rel_path}'] must be a string"))?;
        let full = fixture_dir.join(rel_path);
        match fs::read(&full) {
            Ok(bytes) => {
                let observed = blake3_digest(&bytes);
                if observed != expected {
                    failures.push(format!(
                        "fixture digest mismatch for '{rel_path}': expected={expected}, observed={observed}"
                    ));
                }
            }
            Err(e) => {
                failures.push(format!(
                    "fixture file missing '{}': {e}",
                    full.display()
                ));
            }
        }
    }

    // 2. Run every hand-authored fixture case and compare against expected verdict & exit.
    let cases = manifest
        .get("cases")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| "fixture manifest missing 'cases' array".to_string())?;
    let mut total_cases = 0usize;

    for case in cases {
        total_cases += 1;
        let case_id = case
            .get("id")
            .and_then(JsonValue::as_str)
            .unwrap_or("<unnamed>");
        let expected_verdict = case
            .get("expected_verdict")
            .and_then(JsonValue::as_str)
            .unwrap_or("PASS");
        let expected_exit: u8 = case
            .get("expected_exit")
            .and_then(|v| match v {
                JsonValue::Number(s) => s.parse().ok(),
                _ => None,
            })
            .unwrap_or(0);
        let expected_refusal = case.get("expected_refusal").and_then(JsonValue::as_str);
        let expected_diag = case.get("expected_diagnostic").and_then(JsonValue::as_str);

        let profiles_rel = case
            .get("profiles")
            .and_then(JsonValue::as_str)
            .unwrap_or("registries/build_profiles.toml");
        let profiles_path = if profiles_rel.starts_with("registries/") {
            repo_root.join(profiles_rel)
        } else {
            fixture_dir.join(profiles_rel)
        };
        let profile_id = case.get("profile_id").and_then(JsonValue::as_str);
        let require_m0_pair = case
            .get("require_m0_pair")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false);
        let workspace_union = case
            .get("workspace_union")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false);
        let satellite = case
            .get("satellite")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false);

        let profiles_src = fs::read_to_string(&profiles_path)
            .map_err(|e| format!("case '{case_id}': read {}: {e}", profiles_path.display()))?;
        let profiles_manifest = parse_build_profiles_toml(&profiles_src)
            .map_err(|e| format!("case '{case_id}': parse profiles: {e}"))?;
        let profile = profile_id.and_then(|pid| profiles_manifest.profiles.get(pid));

        let meta_rel = case
            .get("metadata")
            .and_then(JsonValue::as_str)
            .ok_or_else(|| format!("case '{case_id}' missing 'metadata'"))?;
        let meta_src = fs::read_to_string(fixture_dir.join(meta_rel))
            .map_err(|e| format!("case '{case_id}': read metadata '{meta_rel}': {e}"))?;
        let meta = parse_cargo_metadata_json(&meta_src, Some(fixture_dir))
            .map_err(|e| format!("case '{case_id}': parse metadata: {e}"))?;

        let (lock_checksums, lock_digest) = if let Some(lock_rel) =
            case.get("lock").and_then(JsonValue::as_str)
        {
            let lock_src = fs::read_to_string(fixture_dir.join(lock_rel))
                .map_err(|e| format!("case '{case_id}': read lock '{lock_rel}': {e}"))?;
            let cs = parse_cargo_lock_checksums(&lock_src)
                .map_err(|e| format!("case '{case_id}': parse lock: {e}"))?;
            (cs, Some(blake3_digest(lock_src.as_bytes())))
        } else {
            (BTreeMap::new(), None)
        };

        let receipt = if let Some(rcpt_rel) = case.get("receipt").and_then(JsonValue::as_str) {
            let rcpt_src = fs::read_to_string(fixture_dir.join(rcpt_rel))
                .map_err(|e| format!("case '{case_id}': read receipt '{rcpt_rel}': {e}"))?;
            Some(
                parse_profile_receipt_json(&rcpt_src)
                    .map_err(|e| format!("case '{case_id}': parse receipt: {e}"))?,
            )
        } else {
            None
        };

        let mut report = evaluate_profile_deps(
            &meta,
            &EvalOptions {
                profile,
                profiles_manifest: Some(&profiles_manifest),
                require_m0_pair,
                workspace_union_flag: workspace_union,
                satellite_mode: satellite,
                lock_checksums: &lock_checksums,
                lock_digest,
                receipt: receipt.as_ref(),
                deny_policy: &deny_policy,
                extra_layers: &extra_layers,
                allow_missing_runtime: false,
            },
        );

        if let Some(man_rel) = case.get("raw_manifest").and_then(JsonValue::as_str) {
            let man_src = fs::read_to_string(fixture_dir.join(man_rel))
                .map_err(|e| format!("case '{case_id}': read raw_manifest '{man_rel}': {e}"))?;
            check_raw_manifest_sources(
                &man_src,
                man_rel,
                None,
                None,
                profile_id,
                &mut report.diagnostics,
            );
        }

        if let Some(src_rel) = case.get("source_root").and_then(JsonValue::as_str) {
            scan_first_party_l3_dir(
                &fixture_dir.join(src_rel),
                None,
                profile_id,
                &mut report.diagnostics,
            );
        }

        let obs_verdict = if report.passed() { "PASS" } else { "FAIL" };
        let obs_exit = report.exit_code();
        if obs_verdict != expected_verdict || obs_exit != expected_exit {
            failures.push(format!(
                "case '{case_id}': expected ({expected_verdict}, exit {expected_exit}), observed ({obs_verdict}, exit {obs_exit}); diagnostics={:?}",
                report.diagnostics
            ));
        }
        if let Some(exp_ref) = expected_refusal
            && !report.refusal_codes.contains(exp_ref)
        {
            failures.push(format!(
                "case '{case_id}': expected refusal '{exp_ref}', observed {:?}",
                report.refusal_codes
            ));
        }
        if let Some(exp_d) = expected_diag
            && !report.has_diagnostic(exp_d)
        {
            failures.push(format!(
                "case '{case_id}': expected diagnostic '{exp_d}', observed {:?}",
                report
                    .diagnostics
                    .iter()
                    .map(|d| d.code.as_str())
                    .collect::<Vec<_>>()
            ));
        }
    }

    Ok(FixtureCheckSummary {
        total_files_pinned,
        total_cases,
        failures,
    })
}

// ============================================================================
// CLI Entrypoint (`cargo run -p xtask -- check-deps ...`)
// ============================================================================

struct CliArgs {
    deny_path: PathBuf,
    profiles_path: PathBuf,
    profile_id: Option<String>,
    metadata_path: Option<PathBuf>,
    fixture_root: Option<PathBuf>,
    lock_path: Option<PathBuf>,
    receipt_path: Option<PathBuf>,
    raw_manifests: Vec<PathBuf>,
    source_root: Option<PathBuf>,
    adr_dir: PathBuf,
    require_m0_pair: bool,
    workspace_union: bool,
    satellite: bool,
    target_override: Option<String>,
    json_output: bool,
    verify_fixtures: Option<PathBuf>,
    print_blake3: Option<PathBuf>,
}

fn print_help() {
    eprintln!("Usage: cargo run -p xtask -- check-deps [OPTIONS]");
    eprintln!();
    eprintln!("BD-004 dependency, licence, L-3/L-4, BuildProfile receipt, and INT-AS-001 sentinel.");
    eprintln!();
    eprintln!("Options:");
    eprintln!("  --deny <PATH>              Path to deny.toml (default: deny.toml)");
    eprintln!("  --profiles <PATH>          Path to build_profiles.toml (default: registries/build_profiles.toml)");
    eprintln!("  --profile <ID>             Evaluate a specific declared profile (e.g. m0, m0-kill-fsql)");
    eprintln!("  --metadata <PATH>          Evaluate a pinned cargo metadata JSON instead of live cargo metadata");
    eprintln!("  --fixture-root <PATH>      Base directory for ${{FIXTURE_ROOT}} expansion in metadata fixtures");
    eprintln!("  --lock <PATH>              Path to Cargo.lock for checksum & lock_digest binding");
    eprintln!("  --receipt <PATH>           Path to ProfileReceipt JSON to verify digest and feature bindings");
    eprintln!("  --manifest <PATH>          Check raw Cargo.toml source declarations (repeatable)");
    eprintln!("  --source-root <PATH>       Scan fpline-* .rs files under PATH for L-3 (#![feature] / unsafe)");
    eprintln!("  --adr-dir <PATH>           Directory of ADR markdown files (default: docs/adr)");
    eprintln!("  --require-m0-pair          Require both 'm0' and 'm0-kill-fsql' rows in build_profiles.toml");
    eprintln!("  --workspace-union          Flag invocation as workspace-union (always rejected per A-04)");
    eprintln!("  --satellite                Evaluate as an isolated satellite workspace");
    eprintln!("  --target <TRIPLE>          Target triple override for invocation metadata");
    eprintln!("  --verify-fixtures <DIR>    Verify all BLAKE3 digests and expected verdicts under DIR/manifest.json");
    eprintln!("  --print-blake3 <PATH>      Print blake3:<64 hex> of PATH and exit 0");
    eprintln!("  --json                     Emit canonical JSON report on stdout");
    eprintln!("  -h, --help                 Show this help");
}

fn parse_cli_args(args: &[String]) -> Result<Option<CliArgs>, String> {
    let mut cfg = CliArgs {
        deny_path: PathBuf::from("deny.toml"),
        profiles_path: PathBuf::from("registries/build_profiles.toml"),
        profile_id: None,
        metadata_path: None,
        fixture_root: None,
        lock_path: None,
        receipt_path: None,
        raw_manifests: Vec::new(),
        source_root: None,
        adr_dir: PathBuf::from("docs/adr"),
        require_m0_pair: false,
        workspace_union: false,
        satellite: false,
        target_override: None,
        json_output: false,
        verify_fixtures: None,
        print_blake3: None,
    };

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        let next_val = |idx: &mut usize, flag: &str| -> Result<String, String> {
            *idx += 1;
            args.get(*idx)
                .cloned()
                .ok_or_else(|| format!("missing value for {flag}"))
        };
        match arg {
            "-h" | "--help" => {
                print_help();
                return Ok(None);
            }
            "--deny" => cfg.deny_path = PathBuf::from(next_val(&mut i, "--deny")?),
            "--profiles" => cfg.profiles_path = PathBuf::from(next_val(&mut i, "--profiles")?),
            "--profile" => cfg.profile_id = Some(next_val(&mut i, "--profile")?),
            "--metadata" => cfg.metadata_path = Some(PathBuf::from(next_val(&mut i, "--metadata")?)),
            "--fixture-root" => {
                cfg.fixture_root = Some(PathBuf::from(next_val(&mut i, "--fixture-root")?))
            }
            "--lock" => cfg.lock_path = Some(PathBuf::from(next_val(&mut i, "--lock")?)),
            "--receipt" => cfg.receipt_path = Some(PathBuf::from(next_val(&mut i, "--receipt")?)),
            "--manifest" => cfg
                .raw_manifests
                .push(PathBuf::from(next_val(&mut i, "--manifest")?)),
            "--source-root" => {
                cfg.source_root = Some(PathBuf::from(next_val(&mut i, "--source-root")?))
            }
            "--adr-dir" => cfg.adr_dir = PathBuf::from(next_val(&mut i, "--adr-dir")?),
            "--require-m0-pair" => cfg.require_m0_pair = true,
            "--workspace-union" => cfg.workspace_union = true,
            "--satellite" => cfg.satellite = true,
            "--target" => cfg.target_override = Some(next_val(&mut i, "--target")?),
            "--verify-fixtures" => {
                cfg.verify_fixtures = Some(PathBuf::from(next_val(&mut i, "--verify-fixtures")?))
            }
            "--print-blake3" => {
                cfg.print_blake3 = Some(PathBuf::from(next_val(&mut i, "--print-blake3")?))
            }
            "--json" => cfg.json_output = true,
            other => return Err(format!("unknown argument '{other}'")),
        }
        i += 1;
    }

    Ok(Some(cfg))
}

pub fn run(args: &[String]) -> ExitCode {
    let cfg = match parse_cli_args(args) {
        Ok(Some(c)) => c,
        Ok(None) => return ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("check-deps: usage error: {e}");
            print_help();
            return ExitCode::from(2);
        }
    };

    if let Some(p) = &cfg.print_blake3 {
        return match fs::read(p) {
            Ok(bytes) => {
                println!("{}", blake3_digest(&bytes));
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("check-deps: failed to read {}: {e}", p.display());
                ExitCode::from(1)
            }
        };
    }

    if let Some(fdir) = &cfg.verify_fixtures {
        return match verify_fixture_suite(fdir, &cfg.deny_path) {
            Ok(summary) => {
                if cfg.json_output {
                    let mut obj = BTreeMap::new();
                    obj.insert(
                        "verdict".to_string(),
                        JsonValue::Str(
                            if summary.failures.is_empty() {
                                "PASS"
                            } else {
                                "FAIL"
                            }
                            .to_string(),
                        ),
                    );
                    obj.insert(
                        "pinned_files_checked".to_string(),
                        JsonValue::Number(summary.total_files_pinned.to_string()),
                    );
                    obj.insert(
                        "cases_checked".to_string(),
                        JsonValue::Number(summary.total_cases.to_string()),
                    );
                    obj.insert(
                        "failures".to_string(),
                        JsonValue::Array(
                            summary
                                .failures
                                .iter()
                                .map(|f| JsonValue::Str(f.clone()))
                                .collect(),
                        ),
                    );
                    println!("{}", JsonValue::Object(obj).to_canonical_json());
                } else if summary.failures.is_empty() {
                    eprintln!(
                        "check-deps: verified {} pinned fixture files and {} cases cleanly",
                        summary.total_files_pinned, summary.total_cases
                    );
                } else {
                    for f in &summary.failures {
                        eprintln!("check-deps: fixture FAIL: {f}");
                    }
                }
                if summary.failures.is_empty() {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::from(1)
                }
            }
            Err(e) => {
                eprintln!("check-deps: fixture verification error: {e}");
                ExitCode::from(1)
            }
        };
    }

    let deny_src = match fs::read_to_string(&cfg.deny_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("check-deps: failed to read {}: {e}", cfg.deny_path.display());
            return ExitCode::from(1);
        }
    };
    let deny_policy = match parse_deny_toml(&deny_src) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("check-deps: failed to parse {}: {e}", cfg.deny_path.display());
            return ExitCode::from(1);
        }
    };

    let mut pre_diagnostics = Vec::new();
    validate_deny_policy_baseline(&deny_policy, &mut pre_diagnostics);

    let profiles_src = match fs::read_to_string(&cfg.profiles_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!(
                "check-deps: failed to read {}: {e}",
                cfg.profiles_path.display()
            );
            return ExitCode::from(1);
        }
    };
    let profiles_manifest = match parse_build_profiles_toml(&profiles_src) {
        Ok(m) => m,
        Err(e) => {
            eprintln!(
                "check-deps: failed to parse {}: {e}",
                cfg.profiles_path.display()
            );
            return ExitCode::from(1);
        }
    };

    let selected_profile = if let Some(pid) = &cfg.profile_id {
        match profiles_manifest.profiles.get(pid) {
            Some(p) => {
                let mut cloned = p.clone();
                if let Some(triple) = &cfg.target_override {
                    cloned.target_triple = triple.clone();
                }
                Some(cloned)
            }
            None => {
                eprintln!(
                    "check-deps: profile '{pid}' not found in {}",
                    cfg.profiles_path.display()
                );
                return ExitCode::from(1);
            }
        }
    } else {
        None
    };

    let is_live_workspace = cfg.metadata_path.is_none();
    let meta = if let Some(mp) = &cfg.metadata_path {
        let src = match fs::read_to_string(mp) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("check-deps: failed to read metadata {}: {e}", mp.display());
                return ExitCode::from(1);
            }
        };
        let froot = cfg.fixture_root.as_deref().or_else(|| mp.parent());
        match parse_cargo_metadata_json(&src, froot) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("check-deps: failed to parse metadata {}: {e}", mp.display());
                return ExitCode::from(1);
            }
        }
    } else {
        match invoke_live_cargo_metadata() {
            Ok(m) => m,
            Err(e) => {
                eprintln!("check-deps: live cargo metadata failed: {e}");
                return ExitCode::from(1);
            }
        }
    };

    let (lock_checksums, lock_digest) = if let Some(lp) = &cfg.lock_path {
        match fs::read_to_string(lp) {
            Ok(src) => {
                let digest = blake3_digest(src.as_bytes());
                let cs = parse_cargo_lock_checksums(&src).unwrap_or_default();
                (cs, Some(digest))
            }
            Err(e) => {
                eprintln!("check-deps: failed to read lock {}: {e}", lp.display());
                return ExitCode::from(1);
            }
        }
    } else if is_live_workspace && Path::new("Cargo.lock").exists() {
        match fs::read_to_string("Cargo.lock") {
            Ok(src) => {
                let digest = blake3_digest(src.as_bytes());
                let cs = parse_cargo_lock_checksums(&src).unwrap_or_default();
                (cs, Some(digest))
            }
            Err(_) => (BTreeMap::new(), None),
        }
    } else {
        (BTreeMap::new(), None)
    };

    let receipt = if let Some(rp) = &cfg.receipt_path {
        let src = match fs::read_to_string(rp) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("check-deps: failed to read receipt {}: {e}", rp.display());
                return ExitCode::from(1);
            }
        };
        match parse_profile_receipt_json(&src) {
            Ok(r) => Some(r),
            Err(e) => {
                eprintln!("check-deps: failed to parse receipt {}: {e}", rp.display());
                return ExitCode::from(1);
            }
        }
    } else {
        None
    };

    let extra_layers = load_budget_layers(Path::new("registries/budgets.toml"));
    let require_pair = cfg.require_m0_pair || (is_live_workspace && cfg.profile_id.is_none());

    let mut report = evaluate_profile_deps(
        &meta,
        &EvalOptions {
            profile: selected_profile.as_ref(),
            profiles_manifest: Some(&profiles_manifest),
            require_m0_pair: require_pair,
            workspace_union_flag: cfg.workspace_union,
            satellite_mode: cfg.satellite,
            lock_checksums: &lock_checksums,
            lock_digest,
            receipt: receipt.as_ref(),
            deny_policy: &deny_policy,
            extra_layers: &extra_layers,
            allow_missing_runtime: is_live_workspace && selected_profile.is_none(),
        },
    );

    // Prepend baseline deny.toml diagnostics.
    pre_diagnostics.append(&mut report.diagnostics);
    report.diagnostics = pre_diagnostics;

    // Check raw manifests if explicitly provided or on live workspace.
    let ws_root_path = if meta.workspace_root.is_empty() {
        None
    } else {
        Some(PathBuf::from(&meta.workspace_root))
    };
    if !cfg.raw_manifests.is_empty() {
        for mp in &cfg.raw_manifests {
            match fs::read_to_string(mp) {
                Ok(src) => check_raw_manifest_sources(
                    &src,
                    &mp.to_string_lossy(),
                    ws_root_path.as_deref(),
                    Some(mp.as_path()),
                    cfg.profile_id.as_deref(),
                    &mut report.diagnostics,
                ),
                Err(e) => report.diagnostics.push(CheckDiagnostic {
                    code: "manifest_read_error".to_string(),
                    refusal_code: None,
                    profile: cfg.profile_id.clone(),
                    process: None,
                    package: Some(mp.to_string_lossy().to_string()),
                    detail: format!("failed to read {}: {e}", mp.display()),
                }),
            }
        }
    } else if is_live_workspace {
        for pkg in meta.packages.values() {
            if meta.workspace_members.contains(&pkg.id) && !pkg.manifest_path.is_empty() {
                let mp = Path::new(&pkg.manifest_path);
                if let Ok(src) = fs::read_to_string(mp) {
                    check_raw_manifest_sources(
                        &src,
                        &pkg.name,
                        ws_root_path.as_deref(),
                        Some(mp),
                        cfg.profile_id.as_deref(),
                        &mut report.diagnostics,
                    );
                }
            }
        }
    }

    // L-3 first-party `#![feature]` and `unsafe` scan.
    if let Some(src_root) = &cfg.source_root {
        scan_first_party_l3_dir(
            src_root,
            Some(cfg.adr_dir.as_path()),
            cfg.profile_id.as_deref(),
            &mut report.diagnostics,
        );
    } else if is_live_workspace && Path::new("crates").is_dir() {
        scan_first_party_l3_dir(
            Path::new("crates"),
            Some(cfg.adr_dir.as_path()),
            cfg.profile_id.as_deref(),
            &mut report.diagnostics,
        );
    }

    if cfg.json_output {
        println!("{}", report.to_json_value().to_canonical_json());
    } else if report.passed() {
        eprintln!(
            "check-deps: PASS (profile={}, packages={}, resolved_graph_digest={})",
            report.profile_id,
            report.normalized_inventory.len(),
            report.resolved_graph_digest
        );
    } else {
        eprintln!(
            "check-deps: FAIL (profile={}, exit={}, refusals={:?}, diagnostics={})",
            report.profile_id,
            report.exit_code(),
            report.refusal_codes,
            report.diagnostics.len()
        );
        for d in &report.diagnostics {
            eprintln!("  [{}] {}", d.code, d.detail);
        }
    }

    ExitCode::from(report.exit_code())
}

fn invoke_live_cargo_metadata() -> Result<CargoMetadata, String> {
    let output = Command::new("cargo")
        .args(["metadata", "--format-version", "1", "--offline"])
        .output()
        .map_err(|e| format!("failed to spawn `cargo metadata`: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "`cargo metadata` exited with {}: {}",
            output.status,
            stderr.trim()
        ));
    }
    let stdout = String::from_utf8(output.stdout)
        .map_err(|e| format!("non-UTF-8 output from `cargo metadata`: {e}"))?;
    parse_cargo_metadata_json(&stdout, None)
}

// ============================================================================
// Unit, Property, Metamorphic, Negative, Refusal, and Golden Fixture Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> PathBuf {
        // Cargo executes xtask unit tests with CARGO_MANIFEST_DIR = <repo>/xtask.
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        manifest_dir
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or(manifest_dir)
    }

    fn load_repo_deny_policy() -> DenyPolicy {
        let path = repo_root().join("deny.toml");
        let src = fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
        parse_deny_toml(&src).expect("repo deny.toml must parse cleanly")
    }

    fn load_repo_build_profiles() -> BuildProfilesManifest {
        let path = repo_root().join("registries/build_profiles.toml");
        let src = fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
        parse_build_profiles_toml(&src).expect("repo build_profiles.toml must parse cleanly")
    }

    fn mk_pkg(
        id: &str,
        name: &str,
        version: &str,
        source: Option<&str>,
        checksum: Option<&str>,
        license: Option<&str>,
        license_file: Option<&str>,
        manifest_path: &str,
    ) -> MetaPackage {
        MetaPackage {
            id: id.to_string(),
            name: name.to_string(),
            version: version.to_string(),
            source: source.map(ToOwned::to_owned),
            checksum: checksum.map(ToOwned::to_owned),
            license: license.map(ToOwned::to_owned),
            license_file: license_file.map(ToOwned::to_owned),
            manifest_path: manifest_path.to_string(),
            links: None,
            has_build_script: false,
            bin_targets: Vec::new(),
            dependencies: Vec::new(),
            declared_features: BTreeMap::new(),
        }
    }

    fn mk_m0_clean_metadata(include_fsqlite: bool) -> CargoMetadata {
        let ws_root = repo_root().to_string_lossy().to_string();
        let license_abs = repo_root().join("LICENSE").to_string_lossy().to_string();

        let svc_id = "path+file:///ws/crates/fpline-service#fpline-service@0.0.1";
        let cli_id = "path+file:///ws/crates/fpline-cli#fpline-cli@0.0.1";
        let rt_id = "path+file:///ws/crates/fpline-runtime#fpline-runtime@0.0.1";
        let proj_id = "path+file:///ws/crates/fpline-projection#fpline-projection@0.0.1";
        let as_id = "registry+https://github.com/rust-lang/crates.io-index#asupersync@0.7.0";
        let fsql_src = "git+https://github.com/Dicklesworthstone/frankensqlite?rev=2fd94f0f70000000000000000000000000000001#2fd94f0f70000000000000000000000000000001";
        let fsql_id = "git+https://github.com/Dicklesworthstone/frankensqlite?rev=2fd94f0f70000000000000000000000000000001#fsqlite@0.5.1";

        let mut packages = BTreeMap::new();
        let mut ws_members = BTreeSet::new();
        for id in [svc_id, cli_id, rt_id, proj_id] {
            ws_members.insert(id.to_string());
        }

        let mut svc = mk_pkg(
            svc_id,
            "fpline-service",
            "0.0.1",
            None,
            None,
            None,
            Some(&license_abs),
            &format!("{ws_root}/crates/fpline-service/Cargo.toml"),
        );
        svc.bin_targets.push("fplined".to_string());
        packages.insert(svc_id.to_string(), svc);

        let mut cli = mk_pkg(
            cli_id,
            "fpline-cli",
            "0.0.1",
            None,
            None,
            None,
            Some(&license_abs),
            &format!("{ws_root}/crates/fpline-cli/Cargo.toml"),
        );
        cli.bin_targets.push("fpline".to_string());
        packages.insert(cli_id.to_string(), cli);

        packages.insert(
            rt_id.to_string(),
            mk_pkg(
                rt_id,
                "fpline-runtime",
                "0.0.1",
                None,
                None,
                None,
                Some(&license_abs),
                &format!("{ws_root}/crates/fpline-runtime/Cargo.toml"),
            ),
        );
        packages.insert(
            proj_id.to_string(),
            mk_pkg(
                proj_id,
                "fpline-projection",
                "0.0.1",
                None,
                None,
                None,
                Some(&license_abs),
                &format!("{ws_root}/crates/fpline-projection/Cargo.toml"),
            ),
        );
        packages.insert(
            as_id.to_string(),
            mk_pkg(
                as_id,
                "asupersync",
                "0.7.0",
                Some("registry+https://github.com/rust-lang/crates.io-index"),
                Some(FD_AS_00_CHECKSUM),
                None,
                Some(&license_abs),
                "/virtual/asupersync/Cargo.toml",
            ),
        );

        let mut nodes = BTreeMap::new();
        let svc_feats = if include_fsqlite {
            vec!["m0".to_string(), "projection-fsqlite".to_string()]
        } else {
            vec!["m0".to_string(), "projection-segments".to_string()]
        };
        let proj_feats = if include_fsqlite {
            vec!["fsqlite".to_string()]
        } else {
            vec!["segments-only".to_string()]
        };

        nodes.insert(
            svc_id.to_string(),
            ResolveNode {
                id: svc_id.to_string(),
                features: svc_feats,
                deps: vec![
                    ResolveEdge {
                        pkg_id: rt_id.to_string(),
                        name: "fpline_runtime".to_string(),
                        kinds: vec![None],
                    },
                    ResolveEdge {
                        pkg_id: proj_id.to_string(),
                        name: "fpline_projection".to_string(),
                        kinds: vec![None],
                    },
                ],
            },
        );
        nodes.insert(
            cli_id.to_string(),
            ResolveNode {
                id: cli_id.to_string(),
                features: vec!["m0".to_string()],
                deps: vec![ResolveEdge {
                    pkg_id: rt_id.to_string(),
                    name: "fpline_runtime".to_string(),
                    kinds: vec![None],
                }],
            },
        );
        nodes.insert(
            rt_id.to_string(),
            ResolveNode {
                id: rt_id.to_string(),
                features: vec!["m0".to_string()],
                deps: vec![ResolveEdge {
                    pkg_id: as_id.to_string(),
                    name: "asupersync".to_string(),
                    kinds: vec![None],
                }],
            },
        );

        let mut proj_deps = vec![ResolveEdge {
            pkg_id: rt_id.to_string(),
            name: "fpline_runtime".to_string(),
            kinds: vec![None],
        }];
        if include_fsqlite {
            packages.insert(
                fsql_id.to_string(),
                mk_pkg(
                    fsql_id,
                    "fsqlite",
                    "0.5.1",
                    Some(fsql_src),
                    None,
                    None,
                    Some(&license_abs),
                    "/virtual/fsqlite/Cargo.toml",
                ),
            );
            proj_deps.push(ResolveEdge {
                pkg_id: fsql_id.to_string(),
                name: "fsqlite".to_string(),
                kinds: vec![None],
            });
            nodes.insert(
                fsql_id.to_string(),
                ResolveNode {
                    id: fsql_id.to_string(),
                    features: vec![],
                    deps: vec![ResolveEdge {
                        pkg_id: as_id.to_string(),
                        name: "asupersync".to_string(),
                        kinds: vec![None],
                    }],
                },
            );
        }
        nodes.insert(
            proj_id.to_string(),
            ResolveNode {
                id: proj_id.to_string(),
                features: proj_feats,
                deps: proj_deps,
            },
        );
        nodes.insert(
            as_id.to_string(),
            ResolveNode {
                id: as_id.to_string(),
                features: vec!["runtime-core".to_string()],
                deps: vec![],
            },
        );

        CargoMetadata {
            workspace_root: ws_root,
            workspace_members: ws_members,
            packages,
            resolve_root: None,
            resolve_nodes: nodes,
        }
    }

    // ------------------------------------------------------------------------
    // BLAKE3 official vector parity
    // ------------------------------------------------------------------------

    #[test]
    fn blake3_official_vectors() {
        assert_eq!(
            blake3_hex(b""),
            "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"
        );
        assert_eq!(
            blake3_hex(b"abc"),
            "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85"
        );
        let seq = |n: usize| -> Vec<u8> { (0..n).map(|i| (i % 251) as u8).collect() };
        assert_eq!(
            blake3_hex(&seq(64)),
            "4eed7141ea4a5cd4b788606bd23f46e212af9cacebacdc7d1f4c6dc7f2511b98"
        );
        assert_eq!(
            blake3_hex(&seq(1024)),
            "42214739f095a406f3fc83deb889744ac00df831c10daa55189b5d121c855af7"
        );
        assert_eq!(
            blake3_hex(&seq(1025)),
            "d00278ae47eb27b34faecf67b4fe263f82d5412916c1ffd97c8cb7fb814b8444"
        );
        assert_eq!(
            blake3_hex(&seq(2048)),
            "e776b6028c7cd22a4d0ba182a8bf62205d2ef576467e838ed6f2529b85fba24a"
        );
        assert_eq!(
            blake3_hex(&seq(5000)),
            "ee78d92070de3df1c57c37002abf0a6b1a6589acdeef4d8ffac7cf3d9e8f2836"
        );
        let license_bytes = fs::read(repo_root().join("LICENSE")).expect("LICENSE exists");
        assert_eq!(blake3_hex(&license_bytes), RIDER_FULL_LICENSE_BLAKE3);
    }

    // ------------------------------------------------------------------------
    // BD-004 named unit tests
    // ------------------------------------------------------------------------

    #[test]
    fn floating_source() {
        let mut diags = Vec::new();
        let manifest = r#"
[package]
name = "fpline-projection"
version = "0.0.1"

[dependencies]
fsqlite = { git = "https://github.com/Dicklesworthstone/frankensqlite", branch = "main" }
"#;
        check_raw_manifest_sources(manifest, "fpline-projection", None, None, Some("m0"), &mut diags);
        assert!(
            diags.iter().any(|d| d.code == "floating_source"),
            "floating branch must be rejected: {diags:?}"
        );

        // Also test metadata-level git+?branch=main source.
        let mut meta = mk_m0_clean_metadata(false);
        let bad_id = "git+https://github.com/Dicklesworthstone/frankensqlite?branch=main#fsqlite@0.5.1";
        meta.packages.insert(
            bad_id.to_string(),
            mk_pkg(
                bad_id,
                "fsqlite",
                "0.5.1",
                Some("git+https://github.com/Dicklesworthstone/frankensqlite?branch=main#2fd94f0f70000000000000000000000000000001"),
                None,
                Some("MIT"),
                None,
                "/virtual/fsqlite/Cargo.toml",
            ),
        );
        meta.resolve_nodes.insert(
            bad_id.to_string(),
            ResolveNode {
                id: bad_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );
        let svc_id = "path+file:///ws/crates/fpline-service#fpline-service@0.0.1";
        meta.resolve_nodes
            .get_mut(svc_id)
            .expect("svc node")
            .deps
            .push(ResolveEdge {
                pkg_id: bad_id.to_string(),
                name: "fsqlite".to_string(),
                kinds: vec![None],
            });
        let deny = load_repo_deny_policy();
        let pm = load_repo_build_profiles();
        let report = evaluate_profile_deps(
            &meta,
            &EvalOptions {
                profile: pm.profiles.get("m0"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!report.passed());
        assert!(report.has_diagnostic("floating_source"));
    }

    #[test]
    fn local_sibling_path() {
        let mut diags = Vec::new();
        let manifest = r#"
[package]
name = "fpline-runtime"
version = "0.0.1"

[dependencies]
asupersync = { path = "../asupersync" }
"#;
        check_raw_manifest_sources(manifest, "fpline-runtime", None, None, Some("m0"), &mut diags);
        assert!(
            diags.iter().any(|d| d.code == "local_sibling_path"),
            "local sibling path '../asupersync' must be rejected: {diags:?}"
        );

        // Also test metadata-level local sibling path outside workspace_root.
        let mut meta = mk_m0_clean_metadata(false);
        let sib_id = "path+file:///outside/asupersync#asupersync@0.7.0";
        meta.packages.insert(
            sib_id.to_string(),
            mk_pkg(
                sib_id,
                "asupersync",
                "0.7.0",
                None,
                None,
                Some("MIT"),
                None,
                "/outside/asupersync/Cargo.toml",
            ),
        );
        meta.resolve_nodes.insert(
            sib_id.to_string(),
            ResolveNode {
                id: sib_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );
        let rt_id = "path+file:///ws/crates/fpline-runtime#fpline-runtime@0.0.1";
        meta.resolve_nodes.get_mut(rt_id).expect("rt node").deps = vec![ResolveEdge {
            pkg_id: sib_id.to_string(),
            name: "asupersync".to_string(),
            kinds: vec![None],
        }];
        let deny = load_repo_deny_policy();
        let pm = load_repo_build_profiles();
        let report = evaluate_profile_deps(
            &meta,
            &EvalOptions {
                profile: pm.profiles.get("m0-kill-fsql"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(report.has_diagnostic("local_sibling_path"));
    }

    #[test]
    fn runtime_duplicate() {
        let mut meta = mk_m0_clean_metadata(true);
        let license_abs = repo_root().join("LICENSE").to_string_lossy().to_string();
        // Second asupersync at the exact same semver 0.7.0 from a pinned git rev.
        let as_git_src = "git+https://github.com/Dicklesworthstone/asupersync?rev=9c64d5d890000000000000000000000000000000#9c64d5d890000000000000000000000000000000";
        let as_git_id = "git+https://github.com/Dicklesworthstone/asupersync?rev=9c64d5d890000000000000000000000000000000#asupersync@0.7.0";
        meta.packages.insert(
            as_git_id.to_string(),
            mk_pkg(
                as_git_id,
                "asupersync",
                "0.7.0",
                Some(as_git_src),
                None,
                None,
                Some(&license_abs),
                "/virtual/asupersync-git/Cargo.toml",
            ),
        );
        meta.resolve_nodes.insert(
            as_git_id.to_string(),
            ResolveNode {
                id: as_git_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );
        let svc_id = "path+file:///ws/crates/fpline-service#fpline-service@0.0.1";
        meta.resolve_nodes
            .get_mut(svc_id)
            .expect("svc node")
            .deps
            .push(ResolveEdge {
                pkg_id: as_git_id.to_string(),
                name: "asupersync_alt".to_string(),
                kinds: vec![None],
            });

        let deny = load_repo_deny_policy();
        let pm = load_repo_build_profiles();
        let report = evaluate_profile_deps(
            &meta,
            &EvalOptions {
                profile: pm.profiles.get("m0"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!report.passed());
        assert_eq!(report.exit_code(), 8, "FPLINE-REF-501 must exit 8");
        assert!(report.refusal_codes.contains(REFUSAL_SECOND_ASUPERSYNC_ID));
        assert!(report.has_diagnostic("second_asupersync_id"));
    }

    #[test]
    fn production_build_edge() {
        let deny = load_repo_deny_policy();
        let pm = load_repo_build_profiles();

        // Case A: direct tokio normal dependency.
        let mut meta_direct = mk_m0_clean_metadata(false);
        let tok_id = "registry+https://github.com/rust-lang/crates.io-index#tokio@1.40.0";
        meta_direct.packages.insert(
            tok_id.to_string(),
            mk_pkg(
                tok_id,
                "tokio",
                "1.40.0",
                Some("registry+https://github.com/rust-lang/crates.io-index"),
                None,
                Some("MIT"),
                None,
                "/virtual/tokio/Cargo.toml",
            ),
        );
        meta_direct.resolve_nodes.insert(
            tok_id.to_string(),
            ResolveNode {
                id: tok_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );
        let svc_id = "path+file:///ws/crates/fpline-service#fpline-service@0.0.1";
        meta_direct
            .resolve_nodes
            .get_mut(svc_id)
            .expect("svc")
            .deps
            .push(ResolveEdge {
                pkg_id: tok_id.to_string(),
                name: "tokio".to_string(),
                kinds: vec![None],
            });
        let r_direct = evaluate_profile_deps(
            &meta_direct,
            &EvalOptions {
                profile: pm.profiles.get("m0-kill-fsql"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r_direct.passed());
        assert!(r_direct.has_diagnostic("l4_banned_crate"));

        // Case B: tokio through a build dependency of a transitive crate.
        let mut meta_build = mk_m0_clean_metadata(false);
        let helper_id = "registry+https://github.com/rust-lang/crates.io-index#some-helper@0.2.0";
        meta_build.packages.insert(
            helper_id.to_string(),
            mk_pkg(
                helper_id,
                "some-helper",
                "0.2.0",
                Some("registry+https://github.com/rust-lang/crates.io-index"),
                None,
                Some("MIT"),
                None,
                "/virtual/some-helper/Cargo.toml",
            ),
        );
        meta_build.packages.insert(
            tok_id.to_string(),
            mk_pkg(
                tok_id,
                "tokio",
                "1.40.0",
                Some("registry+https://github.com/rust-lang/crates.io-index"),
                None,
                Some("MIT"),
                None,
                "/virtual/tokio/Cargo.toml",
            ),
        );
        meta_build.resolve_nodes.insert(
            tok_id.to_string(),
            ResolveNode {
                id: tok_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );
        meta_build.resolve_nodes.insert(
            helper_id.to_string(),
            ResolveNode {
                id: helper_id.to_string(),
                features: vec![],
                deps: vec![ResolveEdge {
                    pkg_id: tok_id.to_string(),
                    name: "tokio".to_string(),
                    kinds: vec![Some("build".to_string())],
                }],
            },
        );
        meta_build
            .resolve_nodes
            .get_mut(svc_id)
            .expect("svc")
            .deps
            .push(ResolveEdge {
                pkg_id: helper_id.to_string(),
                name: "some_helper".to_string(),
                kinds: vec![None],
            });
        let r_build = evaluate_profile_deps(
            &meta_build,
            &EvalOptions {
                profile: pm.profiles.get("m0-kill-fsql"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r_build.passed());
        assert!(r_build.has_diagnostic("l4_banned_crate"));
    }

    #[test]
    fn smol_banned() {
        let mut meta = mk_m0_clean_metadata(false);
        let smol_id = "registry+https://github.com/rust-lang/crates.io-index#smol@2.0.0";
        meta.packages.insert(
            smol_id.to_string(),
            mk_pkg(
                smol_id,
                "smol",
                "2.0.0",
                Some("registry+https://github.com/rust-lang/crates.io-index"),
                None,
                Some("Apache-2.0 OR MIT"),
                None,
                "/virtual/smol/Cargo.toml",
            ),
        );
        meta.resolve_nodes.insert(
            smol_id.to_string(),
            ResolveNode {
                id: smol_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );
        let svc_id = "path+file:///ws/crates/fpline-service#fpline-service@0.0.1";
        meta.resolve_nodes
            .get_mut(svc_id)
            .expect("svc")
            .deps
            .push(ResolveEdge {
                pkg_id: smol_id.to_string(),
                name: "smol".to_string(),
                kinds: vec![None],
            });

        let deny = load_repo_deny_policy();
        let pm = load_repo_build_profiles();
        let report = evaluate_profile_deps(
            &meta,
            &EvalOptions {
                profile: pm.profiles.get("m0-kill-fsql"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!report.passed());
        assert!(report.has_diagnostic("smol_banned"));
    }

    #[test]
    fn rayon_in_k_or_e() {
        let deny = load_repo_deny_policy();
        let ws_root = repo_root().to_string_lossy().to_string();
        let license_abs = repo_root().join("LICENSE").to_string_lossy().to_string();
        let rayon_id = "registry+https://github.com/rust-lang/crates.io-index#rayon@1.10.0";

        let make_single = |crate_name: &str, layer_profile: &BuildProfile| -> CheckReport {
            let root_id = format!("path+file:///ws/crates/{crate_name}#{crate_name}@0.0.1");
            let mut packages = BTreeMap::new();
            let mut ws_members = BTreeSet::new();
            ws_members.insert(root_id.clone());
            packages.insert(
                root_id.clone(),
                mk_pkg(
                    &root_id,
                    crate_name,
                    "0.0.1",
                    None,
                    None,
                    None,
                    Some(&license_abs),
                    &format!("{ws_root}/crates/{crate_name}/Cargo.toml"),
                ),
            );
            packages.insert(
                rayon_id.to_string(),
                mk_pkg(
                    rayon_id,
                    "rayon",
                    "1.10.0",
                    Some("registry+https://github.com/rust-lang/crates.io-index"),
                    None,
                    Some("MIT OR Apache-2.0"),
                    None,
                    "/virtual/rayon/Cargo.toml",
                ),
            );
            let mut nodes = BTreeMap::new();
            nodes.insert(
                root_id.clone(),
                ResolveNode {
                    id: root_id.clone(),
                    features: vec![],
                    deps: vec![ResolveEdge {
                        pkg_id: rayon_id.to_string(),
                        name: "rayon".to_string(),
                        kinds: vec![None],
                    }],
                },
            );
            nodes.insert(
                rayon_id.to_string(),
                ResolveNode {
                    id: rayon_id.to_string(),
                    features: vec![],
                    deps: vec![],
                },
            );
            let meta = CargoMetadata {
                workspace_root: ws_root.clone(),
                workspace_members: ws_members,
                packages,
                resolve_root: Some(root_id),
                resolve_nodes: nodes,
            };
            evaluate_profile_deps(
                &meta,
                &EvalOptions {
                    profile: Some(layer_profile),
                    profiles_manifest: None,
                    require_m0_pair: false,
                    workspace_union_flag: false,
                    satellite_mode: false,
                    lock_checksums: &BTreeMap::new(),
                    lock_digest: None,
                    receipt: None,
                    deny_policy: &deny,
                    extra_layers: &BTreeMap::new(),
                    allow_missing_runtime: false,
                },
            )
        };

        let mk_prof = |id: &str, pkg: &str, edges: Vec<&str>| {
            let mut proc_map = BTreeMap::new();
            proc_map.insert(
                pkg.to_string(),
                ProcessSpec {
                    os_user: "fpline".to_string(),
                    role: "test".to_string(),
                    package: pkg.to_string(),
                    uses_runtime: false,
                    satellite: false,
                },
            );
            BuildProfile {
                id: id.to_string(),
                binaries: vec![pkg.to_string()],
                features: BTreeMap::new(),
                target_triple: "x86_64-unknown-linux-gnu".to_string(),
                milestone: "M0".to_string(),
                fallbacks: vec![],
                process: proc_map,
                edge_classes_allowed: edges.into_iter().map(ToOwned::to_owned).collect(),
            }
        };

        // K crate (`fpline-claim`) -> rejected.
        let r_k = make_single(
            "fpline-claim",
            &mk_prof("k-test", "fpline-claim", vec!["normal", "build"]),
        );
        assert!(!r_k.passed());
        assert!(r_k.has_diagnostic("rayon_in_k_or_e"));

        // E crate (`fpline-hydro`) -> rejected.
        let r_e = make_single(
            "fpline-hydro",
            &mk_prof("e-test", "fpline-hydro", vec!["normal", "build"]),
        );
        assert!(!r_e.passed());
        assert!(r_e.has_diagnostic("rayon_in_k_or_e"));

        // T lab profile (`fpline-lab`) -> allowed.
        let r_t = make_single(
            "fpline-lab",
            &mk_prof("t-lab", "fpline-lab", vec!["normal", "build", "lab-only"]),
        );
        assert!(r_t.passed(), "rayon must be allowed in T lab profile: {:?}", r_t.diagnostics);
    }

    #[test]
    fn chrono_direct() {
        let deny = load_repo_deny_policy();
        let ws_root = repo_root().to_string_lossy().to_string();
        let license_abs = repo_root().join("LICENSE").to_string_lossy().to_string();
        let time_id = "path+file:///ws/crates/fpline-time#fpline-time@0.0.1";
        let chrono_id = "registry+https://github.com/rust-lang/crates.io-index#chrono@0.4.38";

        let mut time_pkg = mk_pkg(
            time_id,
            "fpline-time",
            "0.0.1",
            None,
            None,
            None,
            Some(&license_abs),
            &format!("{ws_root}/crates/fpline-time/Cargo.toml"),
        );
        time_pkg.dependencies.push(DirectDep {
            name: "chrono".to_string(),
            kind: None,
            optional: false,
        });

        let mut packages = BTreeMap::new();
        packages.insert(time_id.to_string(), time_pkg);
        packages.insert(
            chrono_id.to_string(),
            mk_pkg(
                chrono_id,
                "chrono",
                "0.4.38",
                Some("registry+https://github.com/rust-lang/crates.io-index"),
                None,
                Some("MIT OR Apache-2.0"),
                None,
                "/virtual/chrono/Cargo.toml",
            ),
        );
        let mut nodes = BTreeMap::new();
        nodes.insert(
            time_id.to_string(),
            ResolveNode {
                id: time_id.to_string(),
                features: vec![],
                deps: vec![ResolveEdge {
                    pkg_id: chrono_id.to_string(),
                    name: "chrono".to_string(),
                    kinds: vec![None],
                }],
            },
        );
        nodes.insert(
            chrono_id.to_string(),
            ResolveNode {
                id: chrono_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );
        let mut ws_members = BTreeSet::new();
        ws_members.insert(time_id.to_string());

        let meta = CargoMetadata {
            workspace_root: ws_root,
            workspace_members: ws_members,
            packages,
            resolve_root: Some(time_id.to_string()),
            resolve_nodes: nodes,
        };
        let report = evaluate_profile_deps(
            &meta,
            &EvalOptions {
                profile: None,
                profiles_manifest: None,
                require_m0_pair: false,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: true,
            },
        );
        assert!(!report.passed());
        assert!(report.has_diagnostic("chrono_or_time_direct"));
    }

    #[test]
    fn unsafe_first_party() {
        let src_with_unsafe = r#"
pub fn convert_raw(ptr: *const u64) -> u64 {
    unsafe { *ptr }
}
"#;
        let findings = scan_first_party_l3_source(
            "fpline-units",
            "crates/fpline-units/src/lib.rs",
            src_with_unsafe,
            &[],
        );
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].kind, "unsafe_code");
        assert_eq!(findings[0].item_name.as_deref(), Some("convert_raw"));

        // With an ADR naming crate + function + proof_test -> admitted.
        let adr = "# ADR-L3-01\nCrate: fpline-units\nFunction: convert_raw\nproof_test: units_convert_raw_miri\n".to_string();
        let findings_with_adr = scan_first_party_l3_source(
            "fpline-units",
            "crates/fpline-units/src/lib.rs",
            src_with_unsafe,
            &[adr],
        );
        assert!(findings_with_adr.is_empty());

        // `#![feature(...)]` without ADR -> rejected.
        let src_with_feature = "#![feature(generic_const_exprs)]\npub fn f() {}\n";
        let feat_findings = scan_first_party_l3_source(
            "fpline-units",
            "crates/fpline-units/src/lib.rs",
            src_with_feature,
            &[],
        );
        assert_eq!(feat_findings.len(), 1);
        assert_eq!(feat_findings[0].kind, "feature_attr");

        // `#![forbid(unsafe_code)]`, comments, and strings mentioning `unsafe` -> clean.
        let clean_src = r##"
#![forbid(unsafe_code)]
// Never write unsafe { ... } or #![feature(foo)] in fpline-units!
/* nested /* unsafe fn nope() */ comment */
pub const MSG: &str = "unsafe { #![feature(bar)] }";
pub const RAW: &str = r#"unsafe fn fake() {}"#;
pub fn ok<'a>(x: &'a str) -> char { let _ = '\''; x.chars().next().unwrap_or('a') }
"##;
        let clean_findings = scan_first_party_l3_source(
            "fpline-units",
            "crates/fpline-units/src/lib.rs",
            clean_src,
            &[],
        );
        assert!(clean_findings.is_empty(), "false positive: {clean_findings:?}");
    }

    // ------------------------------------------------------------------------
    // Negative, refusal, rider, satellite, and profile-rejection tests
    // ------------------------------------------------------------------------

    #[test]
    fn rider_integrity_and_unapproved_licence() {
        let orig = fs::read_to_string(repo_root().join("LICENSE")).expect("LICENSE");
        assert_eq!(verify_rider_license_text(&orig), RiderCheckResult::UnmodifiedRider);

        // Single-word modification inside the rider block MUST be rejected.
        let mutated = orig.replace("Anthropic, PBC", "Anthropic, Inc");
        assert_eq!(verify_rider_license_text(&mutated), RiderCheckResult::ModifiedRider);

        // Unapproved SPDX licence (`GPL-3.0`) MUST be rejected.
        let deny = load_repo_deny_policy();
        assert!(spdx_expression_allowed("MIT OR Apache-2.0", &deny.allowed_licenses));
        assert!(spdx_expression_allowed("MIT AND BSD-3-Clause", &deny.allowed_licenses));
        assert!(!spdx_expression_allowed("GPL-3.0", &deny.allowed_licenses));
        assert!(!spdx_expression_allowed("MIT AND GPL-3.0", &deny.allowed_licenses));
    }

    #[test]
    fn all_l4_and_int_as_001_c_bans_present_in_deny_toml() {
        let deny = load_repo_deny_policy();
        let mut diags = Vec::new();
        validate_deny_policy_baseline(&deny, &mut diags);
        assert!(diags.is_empty(), "deny.toml baseline failed: {diags:?}");
    }

    #[test]
    fn kill_fsql_lawful_absence_and_off_profile_ftui_feature() {
        let deny = load_repo_deny_policy();
        let pm = load_repo_build_profiles();

        // Lawful absence: m0-kill-fsql without fsqlite passes.
        let meta_kill = mk_m0_clean_metadata(false);
        let r_kill = evaluate_profile_deps(
            &meta_kill,
            &EvalOptions {
                profile: pm.profiles.get("m0-kill-fsql"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(r_kill.passed(), "KILL-FSQL lawful absence must pass: {:?}", r_kill.diagnostics);

        // Off-profile ftui-runtime `asupersync-executor` activation MUST fail.
        let mut meta_ftui = mk_m0_clean_metadata(false);
        let ftui_id = "registry+https://github.com/rust-lang/crates.io-index#ftui-runtime@0.11.1";
        meta_ftui.packages.insert(
            ftui_id.to_string(),
            mk_pkg(
                ftui_id,
                "ftui-runtime",
                "0.11.1",
                Some("registry+https://github.com/rust-lang/crates.io-index"),
                None,
                Some("MIT"),
                None,
                "/virtual/ftui-runtime/Cargo.toml",
            ),
        );
        meta_ftui.resolve_nodes.insert(
            ftui_id.to_string(),
            ResolveNode {
                id: ftui_id.to_string(),
                features: vec!["asupersync-executor".to_string()],
                deps: vec![],
            },
        );
        let svc_id = "path+file:///ws/crates/fpline-service#fpline-service@0.0.1";
        meta_ftui
            .resolve_nodes
            .get_mut(svc_id)
            .expect("svc")
            .deps
            .push(ResolveEdge {
                pkg_id: ftui_id.to_string(),
                name: "ftui_runtime".to_string(),
                kinds: vec![None],
            });
        let r_ftui = evaluate_profile_deps(
            &meta_ftui,
            &EvalOptions {
                profile: pm.profiles.get("m0-kill-fsql"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r_ftui.passed());
        assert!(r_ftui.has_diagnostic("unadmitted_feature_activation"));
    }

    #[test]
    fn satellite_isolated_passes_and_leaked_into_main_fails() {
        let deny = load_repo_deny_policy();
        let ws_root = repo_root().to_string_lossy().to_string();
        let license_abs = repo_root().join("LICENSE").to_string_lossy().to_string();

        // Isolated satellite `fpline-mcp` pinned to fastmcp =0.14.0 -> asupersync =0.6.2.
        let mcp_id = "path+file:///ws/satellites/fpline-mcp#fpline-mcp@0.0.1";
        let fmcp_id = "registry+https://github.com/rust-lang/crates.io-index#fastmcp@0.14.0";
        let as062_id = "registry+https://github.com/rust-lang/crates.io-index#asupersync@0.6.2";

        let mut packages = BTreeMap::new();
        packages.insert(
            mcp_id.to_string(),
            mk_pkg(
                mcp_id,
                "fpline-mcp",
                "0.0.1",
                None,
                None,
                None,
                Some(&license_abs),
                &format!("{ws_root}/satellites/fpline-mcp/Cargo.toml"),
            ),
        );
        packages.insert(
            fmcp_id.to_string(),
            mk_pkg(
                fmcp_id,
                "fastmcp",
                "0.14.0",
                Some("registry+https://github.com/rust-lang/crates.io-index"),
                None,
                Some("MIT"),
                None,
                "/virtual/fastmcp/Cargo.toml",
            ),
        );
        packages.insert(
            as062_id.to_string(),
            mk_pkg(
                as062_id,
                "asupersync",
                "0.6.2",
                Some("registry+https://github.com/rust-lang/crates.io-index"),
                Some("0000000000000000000000000000000000000000000000000000000000000620"),
                None,
                Some(&license_abs),
                "/virtual/asupersync-0.6.2/Cargo.toml",
            ),
        );

        let mut nodes = BTreeMap::new();
        nodes.insert(
            mcp_id.to_string(),
            ResolveNode {
                id: mcp_id.to_string(),
                features: vec![],
                deps: vec![ResolveEdge {
                    pkg_id: fmcp_id.to_string(),
                    name: "fastmcp".to_string(),
                    kinds: vec![None],
                }],
            },
        );
        nodes.insert(
            fmcp_id.to_string(),
            ResolveNode {
                id: fmcp_id.to_string(),
                features: vec![],
                deps: vec![ResolveEdge {
                    pkg_id: as062_id.to_string(),
                    name: "asupersync".to_string(),
                    kinds: vec![None],
                }],
            },
        );
        nodes.insert(
            as062_id.to_string(),
            ResolveNode {
                id: as062_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );

        let mut ws_members = BTreeSet::new();
        ws_members.insert(mcp_id.to_string());
        let sat_meta = CargoMetadata {
            workspace_root: ws_root.clone(),
            workspace_members: ws_members,
            packages: packages.clone(),
            resolve_root: Some(mcp_id.to_string()),
            resolve_nodes: nodes.clone(),
        };

        let mut proc_map = BTreeMap::new();
        proc_map.insert(
            "fpline-mcp".to_string(),
            ProcessSpec {
                os_user: "fpline-mcp".to_string(),
                role: "satellite".to_string(),
                package: "fpline-mcp".to_string(),
                uses_runtime: true,
                satellite: true,
            },
        );
        let sat_prof = BuildProfile {
            id: "sat-mcp".to_string(),
            binaries: vec!["fpline-mcp".to_string()],
            features: BTreeMap::new(),
            target_triple: "x86_64-unknown-linux-gnu".to_string(),
            milestone: "M1".to_string(),
            fallbacks: vec![],
            process: proc_map,
            edge_classes_allowed: vec![
                "normal".to_string(),
                "build".to_string(),
                "separate-process".to_string(),
            ],
        };
        let r_sat = evaluate_profile_deps(
            &sat_meta,
            &EvalOptions {
                profile: Some(&sat_prof),
                profiles_manifest: None,
                require_m0_pair: false,
                workspace_union_flag: false,
                satellite_mode: true,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(r_sat.passed(), "isolated satellite must pass: {:?}", r_sat.diagnostics);

        // Now leak `fpline-mcp` into main `fplined` -> fails with satellite_in_main_graph AND FPLINE-REF-501!
        let mut main_meta = mk_m0_clean_metadata(false);
        main_meta.workspace_members.insert(mcp_id.to_string());
        for (k, v) in packages {
            main_meta.packages.insert(k, v);
        }
        for (k, v) in nodes {
            main_meta.resolve_nodes.insert(k, v);
        }
        let svc_id = "path+file:///ws/crates/fpline-service#fpline-service@0.0.1";
        main_meta
            .resolve_nodes
            .get_mut(svc_id)
            .expect("svc")
            .deps
            .push(ResolveEdge {
                pkg_id: mcp_id.to_string(),
                name: "fpline_mcp".to_string(),
                kinds: vec![None],
            });
        let pm = load_repo_build_profiles();
        let r_leak = evaluate_profile_deps(
            &main_meta,
            &EvalOptions {
                profile: pm.profiles.get("m0-kill-fsql"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r_leak.passed());
        assert_eq!(r_leak.exit_code(), 8);
        assert!(r_leak.has_diagnostic("satellite_in_main_graph"));
        assert!(r_leak.refusal_codes.contains(REFUSAL_SECOND_ASUPERSYNC_ID));
    }

    #[test]
    fn profile_rejection_cases_missing_fallback_swapped_receipt_feature_drift_union() {
        let deny = load_repo_deny_policy();
        let pm = load_repo_build_profiles();
        let lock_digest = blake3_digest(b"lock-v1");

        let meta_m0 = mk_m0_clean_metadata(true);
        let meta_kill = mk_m0_clean_metadata(false);

        let r_m0 = evaluate_profile_deps(
            &meta_m0,
            &EvalOptions {
                profile: pm.profiles.get("m0"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: Some(lock_digest.clone()),
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(r_m0.passed(), "clean m0 must pass: {:?}", r_m0.diagnostics);

        let r_kill = evaluate_profile_deps(
            &meta_kill,
            &EvalOptions {
                profile: pm.profiles.get("m0-kill-fsql"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: Some(lock_digest.clone()),
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(r_kill.passed(), "clean m0-kill-fsql must pass: {:?}", r_kill.diagnostics);

        // 1. Remove fallback row (`m0-kill-fsql`) -> rejected naming `m0-kill-fsql`.
        let only_m0_toml = r#"
schema = 1
[[profile]]
id = "m0"
binaries = ["fplined", "fpline"]
target_triple = "x86_64-unknown-linux-gnu"
milestone = "M0"
fallbacks = []
edge_classes_allowed = ["normal", "build"]
[profile.features]
fpline-service = ["m0", "projection-fsqlite"]
fpline-projection = ["fsqlite"]
fpline-runtime = ["m0"]
fpline-cli = ["m0"]
[profile.process]
fplined = { os_user = "fplined", role = "daemon", package = "fpline-service", uses_runtime = true }
fpline = { os_user = "fpline-operator", role = "cli", package = "fpline-cli", uses_runtime = true }
"#;
        let pm_no_fb = parse_build_profiles_toml(only_m0_toml).expect("parse");
        let r_missing_fb = evaluate_profile_deps(
            &meta_m0,
            &EvalOptions {
                profile: pm_no_fb.profiles.get("m0"),
                profiles_manifest: Some(&pm_no_fb),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: Some(lock_digest.clone()),
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r_missing_fb.passed());
        assert!(r_missing_fb.has_diagnostic("missing_required_profile"));
        assert!(
            r_missing_fb
                .diagnostics
                .iter()
                .any(|d| d.profile.as_deref() == Some("m0-kill-fsql"))
        );

        // 2. Exchange graph receipts (`m0` receives `m0-kill-fsql`'s resolved_graph_digest) -> rejected with expected & observed digests!
        let swapped_receipt = ProfileReceipt {
            profile_id: "m0".to_string(),
            invocation_mode: "isolated".to_string(),
            cargo_argv: vec!["cargo".to_string(), "metadata".to_string()],
            manifest_digest: pm.canonical_digest.clone(),
            profile_row_digest: pm.profiles["m0"].row_digest(),
            resolved_graph_digest: r_kill.resolved_graph_digest.clone(),
            lock_digest: lock_digest.clone(),
            declared_features: pm.profiles["m0"].features.clone(),
        };
        let r_swapped = evaluate_profile_deps(
            &meta_m0,
            &EvalOptions {
                profile: pm.profiles.get("m0"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: Some(lock_digest.clone()),
                receipt: Some(&swapped_receipt),
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r_swapped.passed());
        assert!(r_swapped.has_diagnostic("resolved_graph_digest_mismatch"));
        let detail = &r_swapped
            .diagnostics
            .iter()
            .find(|d| d.code == "resolved_graph_digest_mismatch")
            .expect("mismatch diag")
            .detail;
        assert!(detail.contains("m0"));
        assert!(detail.contains(&r_kill.resolved_graph_digest));
        assert!(detail.contains(&r_m0.resolved_graph_digest));

        // 3. Change declared features while retaining old receipt -> rejected with profile_row_digest_mismatch & declared_features_drift!
        let mut drifted_pm = pm.clone();
        drifted_pm
            .profiles
            .get_mut("m0")
            .expect("m0")
            .features
            .get_mut("fpline-cli")
            .expect("cli")
            .push("extra-drift".to_string());
        let old_m0_receipt = ProfileReceipt {
            profile_id: "m0".to_string(),
            invocation_mode: "isolated".to_string(),
            cargo_argv: vec!["cargo".to_string(), "metadata".to_string()],
            manifest_digest: pm.canonical_digest.clone(),
            profile_row_digest: pm.profiles["m0"].row_digest(),
            resolved_graph_digest: r_m0.resolved_graph_digest.clone(),
            lock_digest: lock_digest.clone(),
            declared_features: pm.profiles["m0"].features.clone(),
        };
        let r_drift = evaluate_profile_deps(
            &meta_m0,
            &EvalOptions {
                profile: drifted_pm.profiles.get("m0"),
                profiles_manifest: Some(&drifted_pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: Some(lock_digest.clone()),
                receipt: Some(&old_m0_receipt),
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r_drift.passed());
        assert!(r_drift.has_diagnostic("profile_row_digest_mismatch"));
        assert!(r_drift.has_diagnostic("declared_features_drift"));

        // 4. Run a workspace-union profile -> rejected!
        let union_receipt = ProfileReceipt {
            profile_id: "m0".to_string(),
            invocation_mode: "workspace-union".to_string(),
            cargo_argv: vec!["cargo".to_string(), "build".to_string(), "--workspace".to_string()],
            manifest_digest: pm.canonical_digest.clone(),
            profile_row_digest: pm.profiles["m0"].row_digest(),
            resolved_graph_digest: r_m0.resolved_graph_digest.clone(),
            lock_digest: lock_digest.clone(),
            declared_features: pm.profiles["m0"].features.clone(),
        };
        let r_union = evaluate_profile_deps(
            &meta_m0,
            &EvalOptions {
                profile: pm.profiles.get("m0"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: Some(lock_digest),
                receipt: Some(&union_receipt),
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r_union.passed());
        assert!(r_union.has_diagnostic("workspace_union_invocation"));

        // 5. Empty schema-only build_profiles.toml cannot pass as profile evidence.
        let empty_pm = parse_build_profiles_toml("schema = 1\n").expect("schema-only parses");
        let r_empty = evaluate_profile_deps(
            &meta_m0,
            &EvalOptions {
                profile: None,
                profiles_manifest: Some(&empty_pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r_empty.passed());
        assert!(r_empty.has_diagnostic("empty_profile_manifest"));
    }

    // ------------------------------------------------------------------------
    // Property & metamorphic invariants (BD-004)
    // ------------------------------------------------------------------------

    #[test]
    fn prop_reordering_preserves_normalized_evidence() {
        let deny = load_repo_deny_policy();
        // Two build_profiles.toml strings with reversed profile order, reversed array elements,
        // and reordered table keys.
        let toml_a = fs::read_to_string(repo_root().join("registries/build_profiles.toml"))
            .expect("read build_profiles.toml");
        let toml_b = r#"
schema = 1

[[profile]]
milestone = "M0"
target_triple = "x86_64-unknown-linux-gnu"
edge_classes_allowed = ["build", "normal"]
fallbacks = ["KILL-FSQL"]
binaries = ["fpline", "fplined"]
id = "m0-kill-fsql"

[profile.process]
fpline = { uses_runtime = true, package = "fpline-cli", role = "cli", os_user = "fpline-operator" }
fplined = { uses_runtime = true, package = "fpline-service", role = "daemon", os_user = "fplined" }

[profile.features]
fpline-cli = ["m0"]
fpline-runtime = ["m0"]
fpline-projection = ["segments-only"]
fpline-service = ["projection-segments", "m0"]

[[profile]]
milestone = "M0"
target_triple = "x86_64-unknown-linux-gnu"
edge_classes_allowed = ["build", "normal"]
fallbacks = []
binaries = ["fpline", "fplined"]
id = "m0"

[profile.process]
fpline = { uses_runtime = true, package = "fpline-cli", role = "cli", os_user = "fpline-operator" }
fplined = { uses_runtime = true, package = "fpline-service", role = "daemon", os_user = "fplined" }

[profile.features]
fpline-cli = ["m0"]
fpline-runtime = ["m0"]
fpline-projection = ["fsqlite"]
fpline-service = ["projection-fsqlite", "m0"]
"#;
        let pm_a = parse_build_profiles_toml(&toml_a).expect("parse a");
        let pm_b = parse_build_profiles_toml(toml_b).expect("parse b");
        assert_eq!(pm_a.canonical_digest, pm_b.canonical_digest);
        assert_eq!(pm_a.profiles["m0"].row_digest(), pm_b.profiles["m0"].row_digest());
        assert_eq!(
            pm_a.profiles["m0-kill-fsql"].row_digest(),
            pm_b.profiles["m0-kill-fsql"].row_digest()
        );

        // Permute resolve node deps and feature arrays across 16 deterministic rotations.
        let base_meta = mk_m0_clean_metadata(true);
        let base_report = evaluate_profile_deps(
            &base_meta,
            &EvalOptions {
                profile: pm_a.profiles.get("m0"),
                profiles_manifest: Some(&pm_a),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(base_report.passed());

        for perm in 1..=16usize {
            let mut permuted = base_meta.clone();
            for node in permuted.resolve_nodes.values_mut() {
                if !node.deps.is_empty() {
                    let k = perm % node.deps.len();
                    node.deps.rotate_left(k);
                }
                if !node.features.is_empty() {
                    let k = perm % node.features.len();
                    node.features.rotate_left(k);
                }
            }
            let r = evaluate_profile_deps(
                &permuted,
                &EvalOptions {
                    profile: pm_b.profiles.get("m0"),
                    profiles_manifest: Some(&pm_b),
                    require_m0_pair: true,
                    workspace_union_flag: false,
                    satellite_mode: false,
                    lock_checksums: &BTreeMap::new(),
                    lock_digest: None,
                    receipt: None,
                    deny_policy: &deny,
                    extra_layers: &BTreeMap::new(),
                    allow_missing_runtime: false,
                },
            );
            assert!(r.passed());
            assert_eq!(r.resolved_graph_digest, base_report.resolved_graph_digest);
            assert_eq!(r.normalized_inventory, base_report.normalized_inventory);
        }
    }

    #[test]
    fn prop_activating_absent_optional_package_fails() {
        let deny = load_repo_deny_policy();
        let pm = load_repo_build_profiles();
        let license_abs = repo_root().join("LICENSE").to_string_lossy().to_string();

        // Case 1: Turn lawfully absent `fsqlite` on `m0-kill-fsql` into an active feature -> MUST FAIL.
        let meta_fsql_on_kill = mk_m0_clean_metadata(true);
        let r1 = evaluate_profile_deps(
            &meta_fsql_on_kill,
            &EvalOptions {
                profile: pm.profiles.get("m0-kill-fsql"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r1.passed());
        assert!(r1.has_diagnostic("unlawful_fsqlite_on_kill_fsql"));
        assert!(r1.has_diagnostic("unadmitted_feature_activation"));

        // Case 2: Turn lawfully absent `fnx` on M0 into an active package -> MUST FAIL.
        let mut meta_fnx = mk_m0_clean_metadata(true);
        let fnx_id = "registry+https://github.com/rust-lang/crates.io-index#fnx-runtime@0.4.1";
        meta_fnx.packages.insert(
            fnx_id.to_string(),
            mk_pkg(
                fnx_id,
                "fnx-runtime",
                "0.4.1",
                Some("registry+https://github.com/rust-lang/crates.io-index"),
                None,
                None,
                Some(&license_abs),
                "/virtual/fnx-runtime/Cargo.toml",
            ),
        );
        meta_fnx.resolve_nodes.insert(
            fnx_id.to_string(),
            ResolveNode {
                id: fnx_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );
        let svc_id = "path+file:///ws/crates/fpline-service#fpline-service@0.0.1";
        meta_fnx
            .resolve_nodes
            .get_mut(svc_id)
            .expect("svc")
            .deps
            .push(ResolveEdge {
                pkg_id: fnx_id.to_string(),
                name: "fnx_runtime".to_string(),
                kinds: vec![None],
            });
        let r2 = evaluate_profile_deps(
            &meta_fnx,
            &EvalOptions {
                profile: pm.profiles.get("m0"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r2.passed());
        assert!(r2.has_diagnostic("pre_fnx_activation"));
    }

    #[test]
    fn prop_moving_banned_crate_to_dev_only() {
        let deny = load_repo_deny_policy();
        let pm = load_repo_build_profiles();
        let svc_id = "path+file:///ws/crates/fpline-service#fpline-service@0.0.1";

        for banned in ["tokio", "smol", "rand", "reqwest", "petgraph"] {
            let mut meta_normal = mk_m0_clean_metadata(false);
            let bid = format!("registry+https://github.com/rust-lang/crates.io-index#{banned}@1.0.0");
            meta_normal.packages.insert(
                bid.clone(),
                mk_pkg(
                    &bid,
                    banned,
                    "1.0.0",
                    Some("registry+https://github.com/rust-lang/crates.io-index"),
                    None,
                    Some("MIT"),
                    None,
                    &format!("/virtual/{banned}/Cargo.toml"),
                ),
            );
            meta_normal.resolve_nodes.insert(
                bid.clone(),
                ResolveNode {
                    id: bid.clone(),
                    features: vec![],
                    deps: vec![],
                },
            );
            let mut meta_dev = meta_normal.clone();
            meta_normal
                .resolve_nodes
                .get_mut(svc_id)
                .expect("svc")
                .deps
                .push(ResolveEdge {
                    pkg_id: bid.clone(),
                    name: banned.to_string(),
                    kinds: vec![None],
                });
            meta_dev
                .resolve_nodes
                .get_mut(svc_id)
                .expect("svc")
                .deps
                .push(ResolveEdge {
                    pkg_id: bid,
                    name: banned.to_string(),
                    kinds: vec![Some("dev".to_string())],
                });

            // Normal edge in production profile -> FAILS.
            let r_norm = evaluate_profile_deps(
                &meta_normal,
                &EvalOptions {
                    profile: pm.profiles.get("m0-kill-fsql"),
                    profiles_manifest: Some(&pm),
                    require_m0_pair: true,
                    workspace_union_flag: false,
                    satellite_mode: false,
                    lock_checksums: &BTreeMap::new(),
                    lock_digest: None,
                    receipt: None,
                    deny_policy: &deny,
                    extra_layers: &BTreeMap::new(),
                    allow_missing_runtime: false,
                },
            );
            assert!(!r_norm.passed(), "{banned} as normal dep must fail");

            // Dev-only edge in production profile (edge_classes_allowed = ["normal", "build"]) -> PASSES.
            let r_dev_prod = evaluate_profile_deps(
                &meta_dev,
                &EvalOptions {
                    profile: pm.profiles.get("m0-kill-fsql"),
                    profiles_manifest: Some(&pm),
                    require_m0_pair: true,
                    workspace_union_flag: false,
                    satellite_mode: false,
                    lock_checksums: &BTreeMap::new(),
                    lock_digest: None,
                    receipt: None,
                    deny_policy: &deny,
                    extra_layers: &BTreeMap::new(),
                    allow_missing_runtime: false,
                },
            );
            assert!(
                r_dev_prod.passed(),
                "{banned} as dev-only edge in production profile must pass: {:?}",
                r_dev_prod.diagnostics
            );

            // Dev-only edge in a profile that explicitly checks dev edges -> STILL FAILS.
            let mut dev_profile = pm.profiles["m0-kill-fsql"].clone();
            dev_profile.edge_classes_allowed.push("dev".to_string());
            let r_dev_checked = evaluate_profile_deps(
                &meta_dev,
                &EvalOptions {
                    profile: Some(&dev_profile),
                    profiles_manifest: Some(&pm),
                    require_m0_pair: true,
                    workspace_union_flag: false,
                    satellite_mode: false,
                    lock_checksums: &BTreeMap::new(),
                    lock_digest: None,
                    receipt: None,
                    deny_policy: &deny,
                    extra_layers: &BTreeMap::new(),
                    allow_missing_runtime: false,
                },
            );
            assert!(
                !r_dev_checked.passed(),
                "{banned} must still fail in a profile that checks dev edges"
            );
        }
    }

    // ------------------------------------------------------------------------
    // Golden & known-answer fixture suite verification (`data/fixtures/bd-004/`)
    // ------------------------------------------------------------------------

    #[test]
    fn golden_fixtures_blake3_and_verdicts() {
        let root = repo_root();
        let fixture_dir = root.join("data/fixtures/bd-004");
        let deny_path = root.join("deny.toml");
        let summary = verify_fixture_suite(&fixture_dir, &deny_path)
            .expect("fixture suite verification must execute cleanly");
        assert!(
            summary.total_files_pinned >= 10,
            "expected at least 10 BLAKE3-pinned fixture files, got {}",
            summary.total_files_pinned
        );
        assert!(
            summary.total_cases >= 12,
            "expected at least 12 hand-authored fixture cases, got {}",
            summary.total_cases
        );
        assert!(
            summary.failures.is_empty(),
            "golden fixture verification failures: {:#?}",
            summary.failures
        );
    }
}
