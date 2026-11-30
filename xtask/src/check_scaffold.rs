//! BD-001 workspace scaffold checks, std-only TOML parser, and pure-Rust BLAKE3 hasher.
//!
//! Pre-product CI diagnostic check only: never emits `FPLINE-REF-*` product refusal codes.

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

pub(crate) const EXPECTED_TOOLCHAIN: &str = "nightly-2026-08-31";
pub(crate) const EXPECTED_LOCK_SCHEMA: i64 = 1;
pub(crate) const EXPECTED_PROFILES_SCHEMA: i64 = 1;
pub(crate) const REQUIRED_SCAFFOLD_TARGETS: &[&str] = &[
    "x86_64-unknown-linux-gnu",
    "aarch64-apple-darwin",
];
const RESERVED_BINARIES: &[&str] = &[
    "fpline",
    "fplined",
    "fpline-mcp",
    "fpline-tui",
    "fpline-scored",
    "xtask",
];

// ============================================================================
// Pure-Rust std-only BLAKE3 (official spec, single-threaded Merkle tree)
// ============================================================================

pub(crate) mod blake3 {
    const IV: [u32; 8] = [
        0x6A09_E667,
        0xBB67_AE85,
        0x3C6E_F372,
        0xA54F_F53A,
        0x510E_527F,
        0x9B05_688C,
        0x1F83_D9AB,
        0x5BE0_CD19,
    ];

    const MSG_PERMUTATION: [usize; 16] =
        [2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8];

    const BLOCK_LEN: usize = 64;
    const CHUNK_LEN: usize = 1024;

    const CHUNK_START: u32 = 1 << 0;
    const CHUNK_END: u32 = 1 << 1;
    const PARENT: u32 = 1 << 2;
    const ROOT: u32 = 1 << 3;

    #[inline]
    fn g(state: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize, mx: u32, my: u32) {
        state[a] = state[a].wrapping_add(state[b]).wrapping_add(mx);
        state[d] = (state[d] ^ state[a]).rotate_right(16);
        state[c] = state[c].wrapping_add(state[d]);
        state[b] = (state[b] ^ state[c]).rotate_right(12);
        state[a] = state[a].wrapping_add(state[b]).wrapping_add(my);
        state[d] = (state[d] ^ state[a]).rotate_right(8);
        state[c] = state[c].wrapping_add(state[d]);
        state[b] = (state[b] ^ state[c]).rotate_right(7);
    }

    fn round(state: &mut [u32; 16], m: &[u32; 16]) {
        g(state, 0, 4, 8, 12, m[0], m[1]);
        g(state, 1, 5, 9, 13, m[2], m[3]);
        g(state, 2, 6, 10, 14, m[4], m[5]);
        g(state, 3, 7, 11, 15, m[6], m[7]);
        g(state, 0, 5, 10, 15, m[8], m[9]);
        g(state, 1, 6, 11, 12, m[10], m[11]);
        g(state, 2, 7, 8, 13, m[12], m[13]);
        g(state, 3, 4, 9, 14, m[14], m[15]);
    }

    fn permute(m: &mut [u32; 16]) {
        let mut permuted = [0u32; 16];
        for (i, &src) in MSG_PERMUTATION.iter().enumerate() {
            permuted[i] = m[src];
        }
        *m = permuted;
    }

    fn compress(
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
            IV[0],
            IV[1],
            IV[2],
            IV[3],
            counter as u32,
            (counter >> 32) as u32,
            block_len,
            flags,
        ];
        let mut block = *block_words;
        for r in 0..7 {
            round(&mut state, &block);
            if r < 6 {
                permute(&mut block);
            }
        }
        for i in 0..8 {
            state[i] ^= state[i + 8];
            state[i + 8] ^= chaining_value[i];
        }
        state
    }

    fn first_8_words(out: [u32; 16]) -> [u32; 8] {
        [
            out[0], out[1], out[2], out[3], out[4], out[5], out[6], out[7],
        ]
    }

    fn words_from_le_bytes(bytes: &[u8; BLOCK_LEN]) -> [u32; 16] {
        let mut words = [0u32; 16];
        for (w, chunk) in words.iter_mut().zip(bytes.chunks_exact(4)) {
            *w = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        words
    }

    struct Output {
        input_chaining_value: [u32; 8],
        block_words: [u32; 16],
        counter: u64,
        block_len: u32,
        flags: u32,
    }

    impl Output {
        fn chaining_value(&self) -> [u32; 8] {
            first_8_words(compress(
                &self.input_chaining_value,
                &self.block_words,
                self.counter,
                self.block_len,
                self.flags,
            ))
        }

        fn root_hash_bytes(&self) -> [u8; 32] {
            let words = compress(
                &self.input_chaining_value,
                &self.block_words,
                0,
                self.block_len,
                self.flags | ROOT,
            );
            let mut out = [0u8; 32];
            for (i, w) in words[..8].iter().enumerate() {
                out[i * 4..i * 4 + 4].copy_from_slice(&w.to_le_bytes());
            }
            out
        }
    }

    struct ChunkState {
        chaining_value: [u32; 8],
        chunk_counter: u64,
        block: [u8; BLOCK_LEN],
        block_len: usize,
        blocks_compressed: u8,
    }

    impl ChunkState {
        fn new(chunk_counter: u64) -> Self {
            Self {
                chaining_value: IV,
                chunk_counter,
                block: [0u8; BLOCK_LEN],
                block_len: 0,
                blocks_compressed: 0,
            }
        }

        fn len(&self) -> usize {
            BLOCK_LEN * usize::from(self.blocks_compressed) + self.block_len
        }

        fn start_flag(&self) -> u32 {
            if self.blocks_compressed == 0 {
                CHUNK_START
            } else {
                0
            }
        }

        fn update(&mut self, mut input: &[u8]) {
            while !input.is_empty() {
                if self.block_len == BLOCK_LEN {
                    let block_words = words_from_le_bytes(&self.block);
                    self.chaining_value = first_8_words(compress(
                        &self.chaining_value,
                        &block_words,
                        self.chunk_counter,
                        BLOCK_LEN as u32,
                        self.start_flag(),
                    ));
                    self.blocks_compressed += 1;
                    self.block = [0u8; BLOCK_LEN];
                    self.block_len = 0;
                }
                let want = BLOCK_LEN - self.block_len;
                let take = want.min(input.len());
                self.block[self.block_len..self.block_len + take].copy_from_slice(&input[..take]);
                self.block_len += take;
                input = &input[take..];
            }
        }

        fn output(&self) -> Output {
            let block_words = words_from_le_bytes(&self.block);
            Output {
                input_chaining_value: self.chaining_value,
                block_words,
                counter: self.chunk_counter,
                block_len: self.block_len as u32,
                flags: self.start_flag() | CHUNK_END,
            }
        }
    }

    fn parent_output(left: [u32; 8], right: [u32; 8]) -> Output {
        let mut block_words = [0u32; 16];
        block_words[..8].copy_from_slice(&left);
        block_words[8..].copy_from_slice(&right);
        Output {
            input_chaining_value: IV,
            block_words,
            counter: 0,
            block_len: BLOCK_LEN as u32,
            flags: PARENT,
        }
    }

    pub(crate) fn hash(mut input: &[u8]) -> [u8; 32] {
        let mut chunk_state = ChunkState::new(0);
        let mut cv_stack: [[u32; 8]; 54] = [[0u32; 8]; 54];
        let mut cv_stack_len: usize = 0;

        while !input.is_empty() {
            if chunk_state.len() == CHUNK_LEN {
                let mut new_cv = chunk_state.output().chaining_value();
                let mut total_chunks = chunk_state.chunk_counter + 1;
                while total_chunks & 1 == 0 {
                    cv_stack_len -= 1;
                    new_cv = parent_output(cv_stack[cv_stack_len], new_cv).chaining_value();
                    total_chunks >>= 1;
                }
                cv_stack[cv_stack_len] = new_cv;
                cv_stack_len += 1;
                chunk_state = ChunkState::new(chunk_state.chunk_counter + 1);
            }
            let want = CHUNK_LEN - chunk_state.len();
            let take = want.min(input.len());
            chunk_state.update(&input[..take]);
            input = &input[take..];
        }

        let mut output = chunk_state.output();
        while cv_stack_len > 0 {
            cv_stack_len -= 1;
            output = parent_output(cv_stack[cv_stack_len], output.chaining_value());
        }
        output.root_hash_bytes()
    }

    pub(crate) fn hex_digest(input: &[u8]) -> String {
        let bytes = hash(input);
        let mut out = String::with_capacity(64);
        const HEX: &[u8; 16] = b"0123456789abcdef";
        for b in bytes {
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0f) as usize] as char);
        }
        out
    }

    pub(crate) fn prefixed_digest(input: &[u8]) -> String {
        format!("blake3:{}", hex_digest(input))
    }
}

// ============================================================================
// Pure-Rust std-only TOML parser (tables, [[array_tables]], arrays, inline tables)
// ============================================================================

pub(crate) mod toml_lite {
    use std::collections::BTreeMap;

    const MAX_DEPTH: usize = 32;

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(crate) enum Value {
        Str(String),
        Bool(bool),
        Int(i64),
        Array(Vec<Value>),
        Table(BTreeMap<String, Value>),
    }

    impl Value {
        pub(crate) fn as_str(&self) -> Option<&str> {
            match self {
                Self::Str(s) => Some(s.as_str()),
                _ => None,
            }
        }

        pub(crate) fn as_bool(&self) -> Option<bool> {
            match self {
                Self::Bool(b) => Some(*b),
                _ => None,
            }
        }

        pub(crate) fn as_i64(&self) -> Option<i64> {
            match self {
                Self::Int(n) => Some(*n),
                _ => None,
            }
        }

        pub(crate) fn as_array(&self) -> Option<&[Value]> {
            match self {
                Self::Array(arr) => Some(arr.as_slice()),
                _ => None,
            }
        }

        pub(crate) fn as_table(&self) -> Option<&BTreeMap<String, Value>> {
            match self {
                Self::Table(map) => Some(map),
                _ => None,
            }
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(crate) struct Document {
        pub(crate) root: BTreeMap<String, Value>,
        pub(crate) had_multiline_string: bool,
    }

    pub(crate) fn parse(input: &str) -> Result<Document, String> {
        let mut p = Parser::new(input);
        p.parse_document()
    }

    enum PathStep {
        TableKey(String),
        ArrayLast(String),
    }

    struct Parser<'a> {
        bytes: &'a [u8],
        pos: usize,
        line: usize,
        had_multiline_string: bool,
    }

    impl<'a> Parser<'a> {
        fn new(input: &'a str) -> Self {
            let bytes = input.as_bytes();
            // Reject UTF-8 BOM or strip? Rejecting BOM keeps canonical UTF-8 strict.
            Self {
                bytes,
                pos: 0,
                line: 1,
                had_multiline_string: false,
            }
        }

        fn err(&self, msg: &str) -> String {
            format!("toml parse error at line {}: {msg}", self.line)
        }

        fn peek(&self) -> Option<u8> {
            self.bytes.get(self.pos).copied()
        }

        fn peek_at(&self, offset: usize) -> Option<u8> {
            self.bytes.get(self.pos + offset).copied()
        }

        fn bump(&mut self) -> Option<u8> {
            let b = self.peek()?;
            self.pos += 1;
            if b == b'\n' {
                self.line += 1;
            }
            Some(b)
        }

        fn skip_ws(&mut self) {
            while let Some(b) = self.peek() {
                if b == b' ' || b == b'\t' {
                    self.pos += 1;
                } else {
                    break;
                }
            }
        }

        fn skip_comment_to_eol(&mut self) {
            if self.peek() == Some(b'#') {
                while let Some(b) = self.peek() {
                    if b == b'\n' {
                        break;
                    }
                    self.pos += 1;
                }
            }
        }

        fn skip_ws_and_newlines(&mut self) {
            loop {
                self.skip_ws();
                match self.peek() {
                    Some(b'#') => self.skip_comment_to_eol(),
                    Some(b'\r') => {
                        self.pos += 1;
                        if self.peek() == Some(b'\n') {
                            self.pos += 1;
                            self.line += 1;
                        }
                    }
                    Some(b'\n') => {
                        self.pos += 1;
                        self.line += 1;
                    }
                    _ => break,
                }
            }
        }

        fn expect_line_end(&mut self) -> Result<(), String> {
            self.skip_ws();
            self.skip_comment_to_eol();
            match self.peek() {
                None => Ok(()),
                Some(b'\n') => {
                    self.bump();
                    Ok(())
                }
                Some(b'\r') => {
                    self.pos += 1;
                    if self.peek() == Some(b'\n') {
                        self.pos += 1;
                        self.line += 1;
                    }
                    Ok(())
                }
                Some(_) => Err(self.err("unexpected trailing token on line")),
            }
        }

        fn parse_document(&mut self) -> Result<Document, String> {
            if self.bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
                return Err(self.err("UTF-8 BOM is not permitted"));
            }
            let mut root: BTreeMap<String, Value> = BTreeMap::new();
            let mut current_path: Vec<PathStep> = Vec::new();
            let mut explicit_tables: Vec<Vec<String>> = Vec::new();

            loop {
                self.skip_ws_and_newlines();
                let Some(b) = self.peek() else {
                    break;
                };
                if b == b'[' {
                    if self.peek_at(1) == Some(b'[') {
                        self.pos += 2;
                        let keys = self.parse_key_path()?;
                        self.skip_ws();
                        if self.peek() != Some(b']') || self.peek_at(1) != Some(b']') {
                            return Err(self.err("expected `]]` to close array-of-tables header"));
                        }
                        self.pos += 2;
                        self.expect_line_end()?;
                        current_path = self.open_array_table(&mut root, &keys)?;
                    } else {
                        self.pos += 1;
                        let keys = self.parse_key_path()?;
                        self.skip_ws();
                        if self.peek() != Some(b']') {
                            return Err(self.err("expected `]` to close table header"));
                        }
                        self.pos += 1;
                        self.expect_line_end()?;
                        if explicit_tables.contains(&keys) {
                            return Err(self.err("duplicate table header"));
                        }
                        explicit_tables.push(keys.clone());
                        current_path = self.open_table(&mut root, &keys)?;
                    }
                } else {
                    let keys = self.parse_key_path()?;
                    self.skip_ws();
                    if self.peek() != Some(b'=') {
                        return Err(self.err("expected `=` after key"));
                    }
                    self.pos += 1;
                    self.skip_ws();
                    let val = self.parse_value(0)?;
                    self.expect_line_end()?;
                    let target = resolve_table_mut(&mut root, &current_path)
                        .ok_or_else(|| self.err("internal table path resolution failure"))?;
                    insert_dotted_key(target, &keys, val, self.line)?;
                }
            }

            Ok(Document {
                root,
                had_multiline_string: self.had_multiline_string,
            })
        }

        fn open_table(
            &self,
            root: &mut BTreeMap<String, Value>,
            keys: &[String],
        ) -> Result<Vec<PathStep>, String> {
            let mut cur = root;
            let mut path = Vec::with_capacity(keys.len());
            for (idx, k) in keys.iter().enumerate() {
                let is_last = idx + 1 == keys.len();
                let entry = cur
                    .entry(k.clone())
                    .or_insert_with(|| Value::Table(BTreeMap::new()));
                match entry {
                    Value::Table(map) => {
                        path.push(PathStep::TableKey(k.clone()));
                        cur = map;
                    }
                    Value::Array(arr) if !is_last => {
                        let Some(Value::Table(map)) = arr.last_mut() else {
                            return Err(self.err("cannot navigate into non-table array"));
                        };
                        path.push(PathStep::ArrayLast(k.clone()));
                        cur = map;
                    }
                    _ => return Err(self.err("table header conflicts with existing non-table key")),
                }
            }
            Ok(path)
        }

        fn open_array_table(
            &self,
            root: &mut BTreeMap<String, Value>,
            keys: &[String],
        ) -> Result<Vec<PathStep>, String> {
            let mut cur = root;
            let mut path = Vec::with_capacity(keys.len());
            for (idx, k) in keys.iter().enumerate() {
                let is_last = idx + 1 == keys.len();
                if is_last {
                    let entry = cur
                        .entry(k.clone())
                        .or_insert_with(|| Value::Array(Vec::new()));
                    let Value::Array(arr) = entry else {
                        return Err(self.err("array-of-tables conflicts with non-array key"));
                    };
                    arr.push(Value::Table(BTreeMap::new()));
                    path.push(PathStep::ArrayLast(k.clone()));
                    return Ok(path);
                } else {
                    let entry = cur
                        .entry(k.clone())
                        .or_insert_with(|| Value::Table(BTreeMap::new()));
                    match entry {
                        Value::Table(map) => {
                            path.push(PathStep::TableKey(k.clone()));
                            cur = map;
                        }
                        Value::Array(arr) => {
                            let Some(Value::Table(map)) = arr.last_mut() else {
                                return Err(self.err("cannot navigate into non-table array"));
                            };
                            path.push(PathStep::ArrayLast(k.clone()));
                            cur = map;
                        }
                        _ => {
                            return Err(
                                self.err("array-of-tables path conflicts with non-table key")
                            );
                        }
                    }
                }
            }
            Err(self.err("empty array-of-tables header"))
        }

        fn parse_key_path(&mut self) -> Result<Vec<String>, String> {
            let mut parts = Vec::new();
            loop {
                self.skip_ws();
                let part = self.parse_single_key()?;
                parts.push(part);
                self.skip_ws();
                if self.peek() == Some(b'.') {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if parts.is_empty() {
                return Err(self.err("expected key"));
            }
            Ok(parts)
        }

        fn parse_single_key(&mut self) -> Result<String, String> {
            match self.peek() {
                Some(b'"') => self.parse_basic_string(),
                Some(b'\'') => self.parse_literal_string(),
                Some(_) => {
                    let start = self.pos;
                    while let Some(b) = self.peek() {
                        if b.is_ascii_alphanumeric() || b == b'_' || b == b'-' {
                            self.pos += 1;
                        } else {
                            break;
                        }
                    }
                    if self.pos == start {
                        return Err(self.err("invalid bare key"));
                    }
                    std::str::from_utf8(&self.bytes[start..self.pos])
                        .map(|s| s.to_owned())
                        .map_err(|_| self.err("invalid UTF-8 in key"))
                }
                None => Err(self.err("unexpected end of input while parsing key")),
            }
        }

        fn parse_value(&mut self, depth: usize) -> Result<Value, String> {
            if depth > MAX_DEPTH {
                return Err(self.err("maximum nesting depth exceeded"));
            }
            self.skip_ws();
            match self.peek() {
                Some(b'"') => {
                    if self.peek_at(1) == Some(b'"') && self.peek_at(2) == Some(b'"') {
                        self.had_multiline_string = true;
                        Ok(Value::Str(self.parse_multiline_basic_string()?))
                    } else {
                        Ok(Value::Str(self.parse_basic_string()?))
                    }
                }
                Some(b'\'') => {
                    if self.peek_at(1) == Some(b'\'') && self.peek_at(2) == Some(b'\'') {
                        self.had_multiline_string = true;
                        Ok(Value::Str(self.parse_multiline_literal_string()?))
                    } else {
                        Ok(Value::Str(self.parse_literal_string()?))
                    }
                }
                Some(b'[') => self.parse_array(depth + 1),
                Some(b'{') => self.parse_inline_table(depth + 1),
                Some(b't') if self.starts_with_keyword(b"true") => {
                    self.pos += 4;
                    Ok(Value::Bool(true))
                }
                Some(b'f') if self.starts_with_keyword(b"false") => {
                    self.pos += 5;
                    Ok(Value::Bool(false))
                }
                Some(b'+' | b'-' | b'0'..=b'9') => self.parse_integer(),
                _ => Err(self.err("expected TOML value")),
            }
        }

        fn starts_with_keyword(&self, kw: &[u8]) -> bool {
            if !self.bytes[self.pos..].starts_with(kw) {
                return false;
            }
            match self.bytes.get(self.pos + kw.len()) {
                None => true,
                Some(&b) => matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b',' | b']' | b'}' | b'#'),
            }
        }

        fn parse_basic_string(&mut self) -> Result<String, String> {
            self.pos += 1; // opening '"'
            let mut out = String::new();
            while let Some(b) = self.peek() {
                match b {
                    b'"' => {
                        self.pos += 1;
                        return Ok(out);
                    }
                    b'\n' | b'\r' => {
                        return Err(self.err("newline in single-line basic string"));
                    }
                    b'\\' => {
                        self.pos += 1;
                        out.push(self.parse_escape()?);
                    }
                    _ => {
                        let ch = self.next_utf8_char()?;
                        out.push(ch);
                    }
                }
            }
            Err(self.err("unterminated basic string"))
        }

        fn parse_multiline_basic_string(&mut self) -> Result<String, String> {
            self.pos += 3; // opening """
            if self.peek() == Some(b'\r') && self.peek_at(1) == Some(b'\n') {
                self.pos += 2;
                self.line += 1;
            } else if self.peek() == Some(b'\n') {
                self.pos += 1;
                self.line += 1;
            }
            let mut out = String::new();
            while self.pos < self.bytes.len() {
                if self.peek() == Some(b'"')
                    && self.peek_at(1) == Some(b'"')
                    && self.peek_at(2) == Some(b'"')
                {
                    self.pos += 3;
                    return Ok(out);
                }
                if self.peek() == Some(b'\\') {
                    self.pos += 1;
                    out.push(self.parse_escape()?);
                } else {
                    let ch = self.next_utf8_char()?;
                    if ch == '\n' {
                        self.line += 1;
                    }
                    out.push(ch);
                }
            }
            Err(self.err("unterminated multiline basic string"))
        }

        fn parse_literal_string(&mut self) -> Result<String, String> {
            self.pos += 1; // opening '\''
            let start = self.pos;
            while let Some(b) = self.peek() {
                match b {
                    b'\'' => {
                        let s = std::str::from_utf8(&self.bytes[start..self.pos])
                            .map_err(|_| self.err("invalid UTF-8 in literal string"))?
                            .to_owned();
                        self.pos += 1;
                        return Ok(s);
                    }
                    b'\n' | b'\r' => {
                        return Err(self.err("newline in single-line literal string"));
                    }
                    _ => self.pos += 1,
                }
            }
            Err(self.err("unterminated literal string"))
        }

        fn parse_multiline_literal_string(&mut self) -> Result<String, String> {
            self.pos += 3; // opening '''
            if self.peek() == Some(b'\r') && self.peek_at(1) == Some(b'\n') {
                self.pos += 2;
                self.line += 1;
            } else if self.peek() == Some(b'\n') {
                self.pos += 1;
                self.line += 1;
            }
            let start = self.pos;
            while self.pos < self.bytes.len() {
                if self.peek() == Some(b'\'')
                    && self.peek_at(1) == Some(b'\'')
                    && self.peek_at(2) == Some(b'\'')
                {
                    let s = std::str::from_utf8(&self.bytes[start..self.pos])
                        .map_err(|_| self.err("invalid UTF-8 in multiline literal string"))?
                        .to_owned();
                    self.pos += 3;
                    return Ok(s);
                }
                if self.peek() == Some(b'\n') {
                    self.line += 1;
                }
                self.pos += 1;
            }
            Err(self.err("unterminated multiline literal string"))
        }

        fn parse_escape(&mut self) -> Result<char, String> {
            let Some(esc) = self.bump() else {
                return Err(self.err("unexpected end of input in string escape"));
            };
            match esc {
                b'b' => Ok('\u{0008}'),
                b't' => Ok('\t'),
                b'n' => Ok('\n'),
                b'f' => Ok('\u{000C}'),
                b'r' => Ok('\r'),
                b'"' => Ok('"'),
                b'\\' => Ok('\\'),
                b'u' => self.parse_unicode_escape(4),
                b'U' => self.parse_unicode_escape(8),
                _ => Err(self.err("unknown escape sequence in string")),
            }
        }

        fn parse_unicode_escape(&mut self, digits: usize) -> Result<char, String> {
            if self.pos + digits > self.bytes.len() {
                return Err(self.err("truncated unicode escape"));
            }
            let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + digits])
                .map_err(|_| self.err("invalid UTF-8 in unicode escape"))?;
            self.pos += digits;
            let code = u32::from_str_radix(hex, 16)
                .map_err(|_| self.err("invalid hex in unicode escape"))?;
            char::from_u32(code).ok_or_else(|| self.err("invalid unicode scalar value"))
        }

        fn next_utf8_char(&mut self) -> Result<char, String> {
            let rest = std::str::from_utf8(&self.bytes[self.pos..])
                .map_err(|_| self.err("invalid UTF-8 sequence"))?;
            let ch = rest
                .chars()
                .next()
                .ok_or_else(|| self.err("unexpected end of input"))?;
            self.pos += ch.len_utf8();
            Ok(ch)
        }

        fn parse_integer(&mut self) -> Result<Value, String> {
            let start = self.pos;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() || b == b'_' {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            let raw = std::str::from_utf8(&self.bytes[start..self.pos])
                .map_err(|_| self.err("invalid UTF-8 in integer"))?;
            if raw.starts_with('_') || raw.ends_with('_') || raw.contains("__") {
                return Err(self.err("invalid underscore placement in integer"));
            }
            let cleaned: String = raw.chars().filter(|&c| c != '_').collect();
            let n = cleaned
                .parse::<i64>()
                .map_err(|_| self.err("invalid integer literal"))?;
            Ok(Value::Int(n))
        }

        fn parse_array(&mut self, depth: usize) -> Result<Value, String> {
            self.pos += 1; // '['
            let mut items = Vec::new();
            loop {
                self.skip_ws_and_newlines();
                if self.peek() == Some(b']') {
                    self.pos += 1;
                    return Ok(Value::Array(items));
                }
                let v = self.parse_value(depth)?;
                items.push(v);
                self.skip_ws_and_newlines();
                match self.peek() {
                    Some(b',') => {
                        self.pos += 1;
                    }
                    Some(b']') => {
                        self.pos += 1;
                        return Ok(Value::Array(items));
                    }
                    _ => return Err(self.err("expected `,` or `]` in array")),
                }
            }
        }

        fn parse_inline_table(&mut self, depth: usize) -> Result<Value, String> {
            self.pos += 1; // '{'
            let mut map = BTreeMap::new();
            self.skip_ws();
            if self.peek() == Some(b'}') {
                self.pos += 1;
                return Ok(Value::Table(map));
            }
            loop {
                self.skip_ws();
                let keys = self.parse_key_path()?;
                self.skip_ws();
                if self.peek() != Some(b'=') {
                    return Err(self.err("expected `=` in inline table"));
                }
                self.pos += 1;
                self.skip_ws();
                let val = self.parse_value(depth)?;
                insert_dotted_key(&mut map, &keys, val, self.line)?;
                self.skip_ws();
                match self.peek() {
                    Some(b',') => self.pos += 1,
                    Some(b'}') => {
                        self.pos += 1;
                        return Ok(Value::Table(map));
                    }
                    _ => return Err(self.err("expected `,` or `}` in inline table")),
                }
            }
        }
    }

    fn resolve_table_mut<'a>(
        root: &'a mut BTreeMap<String, Value>,
        path: &[PathStep],
    ) -> Option<&'a mut BTreeMap<String, Value>> {
        let mut cur = root;
        for step in path {
            match step {
                PathStep::TableKey(k) => match cur.get_mut(k)? {
                    Value::Table(m) => cur = m,
                    _ => return None,
                },
                PathStep::ArrayLast(k) => match cur.get_mut(k)? {
                    Value::Array(arr) => match arr.last_mut()? {
                        Value::Table(m) => cur = m,
                        _ => return None,
                    },
                    _ => return None,
                },
            }
        }
        Some(cur)
    }

    fn insert_dotted_key(
        table: &mut BTreeMap<String, Value>,
        keys: &[String],
        val: Value,
        line: usize,
    ) -> Result<(), String> {
        let mut cur = table;
        for (idx, k) in keys.iter().enumerate() {
            if idx + 1 == keys.len() {
                if cur.contains_key(k) {
                    return Err(format!("toml parse error at line {line}: duplicate key"));
                }
                cur.insert(k.clone(), val);
                return Ok(());
            }
            let entry = cur
                .entry(k.clone())
                .or_insert_with(|| Value::Table(BTreeMap::new()));
            match entry {
                Value::Table(m) => cur = m,
                _ => {
                    return Err(format!(
                        "toml parse error at line {line}: dotted key conflicts with non-table value"
                    ));
                }
            }
        }
        Ok(())
    }
}

// ============================================================================
// Scaffold validation logic (BD-001)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ScaffoldReport {
    pub(crate) root: PathBuf,
    pub(crate) toolchain_channel: String,
    pub(crate) lock_schema: i64,
    pub(crate) lock_foundation_rows: usize,
    pub(crate) member_manifests_checked: Vec<String>,
    pub(crate) targets_checked: Vec<String>,
    pub(crate) fixture_digests_verified: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProfileShellInfo {
    pub(crate) schema: i64,
    pub(crate) declared_profiles: usize,
}

pub(crate) fn validate_toolchain_str(content: &str, file_label: &str) -> Result<String, String> {
    let doc = toml_lite::parse(content)
        .map_err(|e| format!("scaffold_toolchain_invalid ({file_label}): {e}"))?;
    let Some(table) = doc.root.get("toolchain").and_then(toml_lite::Value::as_table) else {
        return Err(format!(
            "scaffold_toolchain_missing_table ({file_label}): expected `[toolchain]` section"
        ));
    };
    let Some(channel) = table.get("channel").and_then(toml_lite::Value::as_str) else {
        return Err(format!(
            "scaffold_toolchain_missing_channel ({file_label}): expected string `toolchain.channel`"
        ));
    };
    if channel != EXPECTED_TOOLCHAIN {
        return Err(format!(
            "scaffold_toolchain_drift ({file_label}): found `{channel}`, expected `{EXPECTED_TOOLCHAIN}`"
        ));
    }
    Ok(channel.to_owned())
}

pub(crate) fn validate_stack_lock_str(
    content: &str,
    file_label: &str,
    require_empty: bool,
) -> Result<(i64, usize), String> {
    let doc = toml_lite::parse(content)
        .map_err(|e| format!("scaffold_lock_invalid ({file_label}): {e}"))?;
    let Some(schema) = doc.root.get("schema").and_then(toml_lite::Value::as_i64) else {
        return Err(format!(
            "scaffold_lock_missing_schema ({file_label}): expected integer `schema = {EXPECTED_LOCK_SCHEMA}`"
        ));
    };
    if schema != EXPECTED_LOCK_SCHEMA {
        return Err(format!(
            "scaffold_lock_schema_mismatch ({file_label}): found `schema = {schema}`, expected `{EXPECTED_LOCK_SCHEMA}`"
        ));
    }

    let mut row_count = 0usize;
    for (k, v) in &doc.root {
        if k == "schema" {
            continue;
        }
        if k == "foundation" {
            let Some(rows) = v.as_array() else {
                return Err(format!(
                    "scaffold_lock_invalid_foundation ({file_label}): `foundation` must be an array of tables"
                ));
            };
            row_count = rows.len();
        } else {
            return Err(format!(
                "scaffold_lock_unexpected_key ({file_label}): unexpected top-level key `{k}`"
            ));
        }
    }

    if require_empty && row_count != 0 {
        return Err(format!(
            "scaffold_lock_not_empty ({file_label}): expected 0 foundation rows in BD-001 skeleton, found {row_count}"
        ));
    }
    Ok((schema, row_count))
}

/// Validates the schema-only `registries/build_profiles.toml` scaffold fixture owned by BD-001.
/// Must have `schema = 1` and zero declared `[[profile]]` rows.
pub(crate) fn validate_profile_shell_scaffold(
    content: &str,
    file_label: &str,
) -> Result<ProfileShellInfo, String> {
    let doc = toml_lite::parse(content)
        .map_err(|e| format!("scaffold_profile_shell_invalid ({file_label}): {e}"))?;
    let Some(schema) = doc.root.get("schema").and_then(toml_lite::Value::as_i64) else {
        return Err(format!(
            "scaffold_profile_shell_missing_schema ({file_label}): expected `schema = {EXPECTED_PROFILES_SCHEMA}`"
        ));
    };
    if schema != EXPECTED_PROFILES_SCHEMA {
        return Err(format!(
            "scaffold_profile_shell_schema_mismatch ({file_label}): found `schema = {schema}`, expected `{EXPECTED_PROFILES_SCHEMA}`"
        ));
    }

    let mut profile_count = 0usize;
    for (k, v) in &doc.root {
        match k.as_str() {
            "schema" => {}
            "profile" => {
                let Some(arr) = v.as_array() else {
                    return Err(format!(
                        "scaffold_profile_shell_invalid ({file_label}): `profile` must be an array of tables"
                    ));
                };
                profile_count = arr.len();
            }
            other => {
                return Err(format!(
                    "scaffold_profile_shell_unexpected_key ({file_label}): unexpected top-level key `{other}`"
                ));
            }
        }
    }

    if profile_count != 0 {
        return Err(format!(
            "scaffold_profile_shell_not_empty ({file_label}): BD-001 scaffold fixture must declare 0 profiles, found {profile_count}"
        ));
    }
    Ok(ProfileShellInfo {
        schema,
        declared_profiles: profile_count,
    })
}

/// Validates a `build_profiles.toml` manifest when presented as a shipped profile manifest
/// (BD-005 contract: a schema-only shell with zero declared profiles MUST fail with the
/// `missing_profile` diagnostic).
pub(crate) fn validate_shipped_profiles_manifest(
    content: &str,
    file_label: &str,
) -> Result<usize, String> {
    let doc = toml_lite::parse(content)
        .map_err(|e| format!("profile_manifest_invalid ({file_label}): {e}"))?;
    let Some(schema) = doc.root.get("schema").and_then(toml_lite::Value::as_i64) else {
        return Err(format!(
            "profile_manifest_missing_schema ({file_label}): expected `schema = {EXPECTED_PROFILES_SCHEMA}`"
        ));
    };
    if schema != EXPECTED_PROFILES_SCHEMA {
        return Err(format!(
            "profile_manifest_schema_mismatch ({file_label}): found `schema = {schema}`, expected `{EXPECTED_PROFILES_SCHEMA}`"
        ));
    }
    let count = doc
        .root
        .get("profile")
        .and_then(toml_lite::Value::as_array)
        .map_or(0, |a| a.len());
    if count == 0 {
        return Err(format!(
            "missing_profile ({file_label}): shipped build_profiles manifest declares 0 profiles; schema-only scaffold shell supplies no qualifying evidence"
        ));
    }
    Ok(count)
}

/// Validates a root workspace `Cargo.toml` string (including an empty `members = []` skeleton).
/// Returns `(members, workspace_publish_false)`.
pub(crate) fn validate_root_workspace_manifest_str(
    content: &str,
    file_label: &str,
) -> Result<(Vec<String>, bool), String> {
    let doc = toml_lite::parse(content)
        .map_err(|e| format!("scaffold_manifest_invalid ({file_label}): {e}"))?;
    let Some(ws) = doc.root.get("workspace").and_then(toml_lite::Value::as_table) else {
        return Err(format!(
            "scaffold_manifest_missing_workspace ({file_label}): expected `[workspace]` section"
        ));
    };

    let members = match ws.get("members") {
        None => Vec::new(),
        Some(v) => {
            let Some(arr) = v.as_array() else {
                return Err(format!(
                    "scaffold_manifest_invalid_members ({file_label}): `workspace.members` must be an array of strings"
                ));
            };
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                let Some(s) = item.as_str() else {
                    return Err(format!(
                        "scaffold_manifest_invalid_members ({file_label}): every entry in `workspace.members` must be a string"
                    ));
                };
                out.push(s.to_owned());
            }
            out
        }
    };

    let ws_publish_false = if let Some(ws_pkg) = ws.get("package").and_then(toml_lite::Value::as_table)
    {
        match ws_pkg.get("publish") {
            Some(toml_lite::Value::Bool(false)) => true,
            Some(toml_lite::Value::Bool(true)) => {
                return Err(format!(
                    "scaffold_publish_not_false ({file_label}): `[workspace.package].publish` must be `false`, found `true`"
                ));
            }
            Some(_) => {
                return Err(format!(
                    "scaffold_publish_not_false ({file_label}): `[workspace.package].publish` must be boolean `false`"
                ));
            }
            None => false,
        }
    } else {
        false
    };

    // If root Cargo.toml also has a [package] section, validate it too.
    if doc.root.contains_key("package") {
        validate_package_manifest_doc(&doc, file_label, ws_publish_false)?;
    }

    Ok((members, ws_publish_false))
}

/// Validates a member package `Cargo.toml` string:
/// - `publish = false` (or `publish.workspace = true` when `[workspace.package].publish = false`)
/// - D-32 reserved names (rejects `fpipe` / `fpipe-*`; requires `xtask` or `fpline-*` crate names)
pub(crate) fn validate_package_manifest_str(
    content: &str,
    file_label: &str,
    workspace_publish_false: bool,
) -> Result<String, String> {
    let doc = toml_lite::parse(content)
        .map_err(|e| format!("scaffold_manifest_invalid ({file_label}): {e}"))?;
    validate_package_manifest_doc(&doc, file_label, workspace_publish_false)
}

fn validate_package_manifest_doc(
    doc: &toml_lite::Document,
    file_label: &str,
    workspace_publish_false: bool,
) -> Result<String, String> {
    let Some(pkg) = doc.root.get("package").and_then(toml_lite::Value::as_table) else {
        return Err(format!(
            "scaffold_manifest_missing_package ({file_label}): expected `[package]` section"
        ));
    };

    let Some(name) = pkg.get("name").and_then(toml_lite::Value::as_str) else {
        return Err(format!(
            "scaffold_manifest_missing_name ({file_label}): expected `[package].name`"
        ));
    };

    validate_reserved_crate_name(name, file_label)?;

    match pkg.get("publish") {
        Some(toml_lite::Value::Bool(false)) => {}
        Some(toml_lite::Value::Table(t))
            if t.get("workspace") == Some(&toml_lite::Value::Bool(true))
                && workspace_publish_false => {}
        Some(toml_lite::Value::Bool(true)) => {
            return Err(format!(
                "scaffold_publish_true_rejected ({file_label}): `[package].publish = true` is forbidden by D-32; set `publish = false`"
            ));
        }
        Some(_) => {
            return Err(format!(
                "scaffold_publish_not_false ({file_label}): `[package].publish` must be `false` (D-32)"
            ));
        }
        None => {
            return Err(format!(
                "scaffold_publish_missing ({file_label}): `[package].publish = false` must be set explicitly (D-32)"
            ));
        }
    }

    // Check any [[bin]] target names against D-32.
    if let Some(bins) = doc.root.get("bin").and_then(toml_lite::Value::as_array) {
        for bin in bins {
            if let Some(bin_name) = bin
                .as_table()
                .and_then(|t| t.get("name"))
                .and_then(toml_lite::Value::as_str)
            {
                validate_reserved_binary_name(bin_name, file_label)?;
            }
        }
    }

    Ok(name.to_owned())
}

fn validate_reserved_crate_name(name: &str, file_label: &str) -> Result<(), String> {
    if name == "fpipe" || name.starts_with("fpipe-") || name.starts_with("fpipe_") {
        return Err(format!(
            "scaffold_reserved_name_rejected ({file_label}): crate name `{name}` collides with unrelated crates.io `fpipe`; D-32 reserves prefix `fpline-`"
        ));
    }
    if name != "xtask" && !name.starts_with("fpline-") {
        return Err(format!(
            "scaffold_reserved_name_rejected ({file_label}): crate name `{name}` violates D-32 (expected `xtask` or `fpline-*`)"
        ));
    }
    Ok(())
}

fn validate_reserved_binary_name(name: &str, file_label: &str) -> Result<(), String> {
    if name == "fpipe" || name.starts_with("fpipe-") || name.starts_with("fpipe_") {
        return Err(format!(
            "scaffold_reserved_name_rejected ({file_label}): binary name `{name}` collides with unrelated crates.io `fpipe`; D-32 reserves `fpline` binaries"
        ));
    }
    if !RESERVED_BINARIES.contains(&name) && !name.starts_with("fpline-") {
        return Err(format!(
            "scaffold_reserved_name_rejected ({file_label}): binary name `{name}` is not in D-32 reserved binary set"
        ));
    }
    Ok(())
}

/// Validates target scaffold fixture TOML for a target triple (`x86_64-unknown-linux-gnu`
/// or `aarch64-apple-darwin`).
pub(crate) fn validate_target_fixture_str(
    content: &str,
    expected_target: &str,
    file_label: &str,
) -> Result<(), String> {
    let doc = toml_lite::parse(content)
        .map_err(|e| format!("scaffold_target_fixture_invalid ({file_label}): {e}"))?;
    let schema = doc.root.get("schema").and_then(toml_lite::Value::as_i64);
    if schema != Some(1) {
        return Err(format!(
            "scaffold_target_fixture_schema ({file_label}): expected `schema = 1`"
        ));
    }
    let target = doc.root.get("target").and_then(toml_lite::Value::as_str);
    if target != Some(expected_target) {
        return Err(format!(
            "scaffold_target_fixture_mismatch ({file_label}): expected target `{expected_target}`, found `{target:?}`"
        ));
    }
    let toolchain = doc.root.get("toolchain").and_then(toml_lite::Value::as_str);
    if toolchain != Some(EXPECTED_TOOLCHAIN) {
        return Err(format!(
            "scaffold_target_fixture_toolchain ({file_label}): expected toolchain `{EXPECTED_TOOLCHAIN}`"
        ));
    }
    let lock_schema = doc.root.get("lock_schema").and_then(toml_lite::Value::as_i64);
    if lock_schema != Some(EXPECTED_LOCK_SCHEMA) {
        return Err(format!(
            "scaffold_target_fixture_lock ({file_label}): expected `lock_schema = {EXPECTED_LOCK_SCHEMA}`"
        ));
    }
    let profile_shell = doc
        .root
        .get("profile_shell")
        .and_then(toml_lite::Value::as_str);
    if profile_shell != Some("build_profiles.toml") {
        return Err(format!(
            "scaffold_target_fixture_profile_shell ({file_label}): expected `profile_shell = \"build_profiles.toml\"`"
        ));
    }
    Ok(())
}

/// Verifies `data/fixtures/bd-001/manifest.toml` BLAKE3 digests against every pinned fixture file.
pub(crate) fn validate_fixture_manifest(fixture_dir: &Path) -> Result<usize, String> {
    let manifest_path = fixture_dir.join("manifest.toml");
    let manifest_label = manifest_path.display().to_string();
    let content = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("scaffold_fixture_manifest_read ({manifest_label}): {e}"))?;
    let doc = toml_lite::parse(&content)
        .map_err(|e| format!("scaffold_fixture_manifest_parse ({manifest_label}): {e}"))?;

    if doc.root.get("schema").and_then(toml_lite::Value::as_i64) != Some(1) {
        return Err(format!(
            "scaffold_fixture_manifest_schema ({manifest_label}): expected `schema = 1`"
        ));
    }

    let Some(entries) = doc.root.get("fixture").and_then(toml_lite::Value::as_array) else {
        return Err(format!(
            "scaffold_fixture_manifest_empty ({manifest_label}): expected `[[fixture]]` entries"
        ));
    };
    if entries.is_empty() {
        return Err(format!(
            "scaffold_fixture_manifest_empty ({manifest_label}): `[[fixture]]` must be non-empty"
        ));
    }

    let mut verified = 0usize;
    for entry in entries {
        let Some(tbl) = entry.as_table() else {
            return Err(format!(
                "scaffold_fixture_manifest_entry ({manifest_label}): `[[fixture]]` row must be a table"
            ));
        };
        let Some(rel_path) = tbl.get("path").and_then(toml_lite::Value::as_str) else {
            return Err(format!(
                "scaffold_fixture_manifest_entry ({manifest_label}): missing `path`"
            ));
        };
        let Some(expected_digest) = tbl.get("blake3").and_then(toml_lite::Value::as_str) else {
            return Err(format!(
                "scaffold_fixture_manifest_entry ({manifest_label}): missing `blake3` for `{rel_path}`"
            ));
        };
        if !is_valid_blake3_digest(expected_digest) {
            return Err(format!(
                "scaffold_fixture_manifest_digest_format ({manifest_label}): invalid BLAKE3 digest format for `{rel_path}`"
            ));
        }
        if !is_safe_relative_path(rel_path) {
            return Err(format!(
                "scaffold_fixture_manifest_path ({manifest_label}): unsafe fixture path `{rel_path}`"
            ));
        }
        let full_path = fixture_dir.join(rel_path);
        let bytes = fs::read(&full_path).map_err(|e| {
            format!(
                "scaffold_fixture_missing ({}): {e}",
                full_path.display()
            )
        })?;
        let actual_digest = blake3::prefixed_digest(&bytes);
        if actual_digest != expected_digest {
            return Err(format!(
                "scaffold_fixture_digest_mismatch ({}): expected `{expected_digest}`, observed `{actual_digest}`",
                full_path.display()
            ));
        }
        verified += 1;
    }

    Ok(verified)
}

pub(crate) fn is_valid_blake3_digest(s: &str) -> bool {
    let Some(hex) = s.strip_prefix("blake3:") else {
        return false;
    };
    hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_safe_relative_path(rel: &str) -> bool {
    if rel.is_empty() {
        return false;
    }
    let path = Path::new(rel);
    if path.is_absolute() {
        return false;
    }
    path.components().all(|c| matches!(c, Component::Normal(_)))
}

pub(crate) fn check_workspace_scaffold(
    root: &Path,
    fixture_dir: Option<&Path>,
    target_filter: Option<&str>,
    require_empty_lock: bool,
) -> Result<ScaffoldReport, String> {
    // 1. Root Cargo.toml
    let root_cargo_path = root.join("Cargo.toml");
    let root_cargo_label = root_cargo_path.display().to_string();
    let root_cargo_str = fs::read_to_string(&root_cargo_path)
        .map_err(|e| format!("scaffold_root_manifest_read ({root_cargo_label}): {e}"))?;
    let (members, ws_publish_false) =
        validate_root_workspace_manifest_str(&root_cargo_str, &root_cargo_label)?;

    // 2. Every workspace member Cargo.toml
    let mut checked_members = Vec::new();
    for member in &members {
        if member.contains('*') {
            return Err(format!(
                "scaffold_member_glob_unsupported ({root_cargo_label}): explicit member paths required in BD-001 scaffold, found `{member}`"
            ));
        }
        if !is_safe_relative_path(member) {
            return Err(format!(
                "scaffold_member_path_unsafe ({root_cargo_label}): workspace member path `{member}` must be a clean relative path"
            ));
        }
        let member_manifest = root.join(member).join("Cargo.toml");
        let label = member_manifest.display().to_string();
        let content = fs::read_to_string(&member_manifest)
            .map_err(|e| format!("scaffold_member_manifest_read ({label}): {e}"))?;
        let pkg_name = validate_package_manifest_str(&content, &label, ws_publish_false)?;
        checked_members.push(format!("{member} ({pkg_name})"));
    }

    // Also inspect any crates/*/Cargo.toml directories if present (even if forgotten from members).
    let crates_dir = root.join("crates");
    if crates_dir.is_dir() {
        let entries = fs::read_dir(&crates_dir)
            .map_err(|e| format!("scaffold_crates_dir_read ({}): {e}", crates_dir.display()))?;
        let mut crate_paths: Vec<PathBuf> = entries
            .filter_map(|res| res.ok().map(|e| e.path()))
            .collect();
        crate_paths.sort();
        for dir in crate_paths {
            let manifest = dir.join("Cargo.toml");
            if manifest.is_file() {
                let label = manifest.display().to_string();
                let content = fs::read_to_string(&manifest)
                    .map_err(|e| format!("scaffold_crate_manifest_read ({label}): {e}"))?;
                let pkg_name = validate_package_manifest_str(&content, &label, ws_publish_false)?;
                let entry_desc = format!("{} ({pkg_name})", dir.display());
                if !checked_members.contains(&entry_desc) {
                    checked_members.push(entry_desc);
                }
            }
        }
    }

    // 3. rust-toolchain.toml
    let tc_path = root.join("rust-toolchain.toml");
    let tc_label = tc_path.display().to_string();
    let tc_str = fs::read_to_string(&tc_path)
        .map_err(|e| format!("scaffold_toolchain_read ({tc_label}): {e}"))?;
    let toolchain_channel = validate_toolchain_str(&tc_str, &tc_label)?;

    // 4. franken-stack.lock
    let lock_path = root.join("franken-stack.lock");
    let lock_label = lock_path.display().to_string();
    let lock_str = fs::read_to_string(&lock_path)
        .map_err(|e| format!("scaffold_lock_read ({lock_label}): {e}"))?;
    let (lock_schema, lock_foundation_rows) =
        validate_stack_lock_str(&lock_str, &lock_label, require_empty_lock)?;

    // 5. Optional scaffold fixture verification (schema-only build_profiles.toml, target fixtures, BLAKE3 manifest)
    let mut targets_checked = Vec::new();
    let mut fixture_digests_verified = 0usize;
    if let Some(fdir) = fixture_dir {
        let shell_path = fdir.join("build_profiles.toml");
        let shell_label = shell_path.display().to_string();
        let shell_str = fs::read_to_string(&shell_path)
            .map_err(|e| format!("scaffold_profile_shell_read ({shell_label}): {e}"))?;
        validate_profile_shell_scaffold(&shell_str, &shell_label)?;

        let targets_to_check: Vec<&str> = match target_filter {
            Some(t) => {
                if !REQUIRED_SCAFFOLD_TARGETS.contains(&t) {
                    return Err(format!(
                        "scaffold_target_unknown: target `{t}` is not in required BD-001 targets {REQUIRED_SCAFFOLD_TARGETS:?}"
                    ));
                }
                vec![t]
            }
            None => REQUIRED_SCAFFOLD_TARGETS.to_vec(),
        };

        for target in targets_to_check {
            let tpath = fdir.join("targets").join(format!("{target}.toml"));
            let tlabel = tpath.display().to_string();
            let tstr = fs::read_to_string(&tpath)
                .map_err(|e| format!("scaffold_target_fixture_read ({tlabel}): {e}"))?;
            validate_target_fixture_str(&tstr, target, &tlabel)?;
            targets_checked.push(target.to_owned());
        }

        fixture_digests_verified = validate_fixture_manifest(fdir)?;
    }

    Ok(ScaffoldReport {
        root: root.to_path_buf(),
        toolchain_channel,
        lock_schema,
        lock_foundation_rows,
        member_manifests_checked: checked_members,
        targets_checked,
        fixture_digests_verified,
    })
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn run(args: &[String]) -> ExitCode {
    let mut root = PathBuf::from(".");
    let mut fixture_dir: Option<PathBuf> = None;
    let mut skip_fixtures = false;
    let mut target_filter: Option<String> = None;
    let mut require_empty_lock = true;
    let mut json_out = false;
    let mut blake3_file: Option<PathBuf> = None;
    let mut check_shipped_profiles: Option<PathBuf> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                eprintln!("Usage: cargo run -p xtask -- check-scaffold [options]");
                eprintln!();
                eprintln!("Options:");
                eprintln!("  --root <dir>                   Workspace root (default: .)");
                eprintln!("  --fixture-dir <dir>            BD-001 fixture dir (default: <root>/data/fixtures/bd-001)");
                eprintln!("  --skip-fixtures                Skip fixture manifest & target checks (for synthetic workspaces)");
                eprintln!("  --target <triple>              Validate a specific target scaffold fixture");
                eprintln!("  --allow-populated-lock         Allow non-empty [[foundation]] rows in franken-stack.lock");
                eprintln!("  --check-shipped-profiles <f>   Validate <f> as a shipped build_profiles manifest (rejects empty shell)");
                eprintln!("  --blake3 <file>                Print `blake3:<64 hex>` digest of <file> (or `-` for stdin)");
                eprintln!("  --json                         Emit machine-readable JSON report");
                return ExitCode::SUCCESS;
            }
            "--root" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("check-scaffold: --root requires a path");
                    return ExitCode::from(2);
                };
                root = PathBuf::from(v);
            }
            "--fixture-dir" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("check-scaffold: --fixture-dir requires a path");
                    return ExitCode::from(2);
                };
                fixture_dir = Some(PathBuf::from(v));
            }
            "--skip-fixtures" => {
                skip_fixtures = true;
            }
            "--target" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("check-scaffold: --target requires a target triple");
                    return ExitCode::from(2);
                };
                target_filter = Some(v.clone());
            }
            "--allow-populated-lock" => {
                require_empty_lock = false;
            }
            "--check-shipped-profiles" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("check-scaffold: --check-shipped-profiles requires a path");
                    return ExitCode::from(2);
                };
                check_shipped_profiles = Some(PathBuf::from(v));
            }
            "--blake3" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("check-scaffold: --blake3 requires a file path or `-`");
                    return ExitCode::from(2);
                };
                blake3_file = Some(PathBuf::from(v));
            }
            "--json" => {
                json_out = true;
            }
            other => {
                eprintln!("check-scaffold: unknown argument `{other}`");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }

    if let Some(path) = blake3_file {
        let data = if path.as_os_str() == "-" {
            use std::io::Read;
            let mut buf = Vec::new();
            if let Err(e) = std::io::stdin().read_to_end(&mut buf) {
                eprintln!("check-scaffold: failed reading stdin: {e}");
                return ExitCode::FAILURE;
            }
            buf
        } else {
            match fs::read(&path) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("check-scaffold: failed reading {}: {e}", path.display());
                    return ExitCode::FAILURE;
                }
            }
        };
        println!("{}", blake3::prefixed_digest(&data));
        return ExitCode::SUCCESS;
    }

    if let Some(profile_path) = check_shipped_profiles {
        let label = profile_path.display().to_string();
        let content = match fs::read_to_string(&profile_path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("check-scaffold: failed reading {label}: {e}");
                return ExitCode::FAILURE;
            }
        };
        return match validate_shipped_profiles_manifest(&content, &label) {
            Ok(count) => {
                if json_out {
                    println!("{{\"status\":\"ok\",\"declared_profiles\":{count}}}");
                } else {
                    println!("check-scaffold: OK ({label}, {count} declared profiles)");
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("check-scaffold: FAIL: {err}");
                ExitCode::FAILURE
            }
        };
    }

    let resolved_fixture_dir = if skip_fixtures {
        None
    } else {
        Some(fixture_dir.unwrap_or_else(|| root.join("data/fixtures/bd-001")))
    };

    match check_workspace_scaffold(
        &root,
        resolved_fixture_dir.as_deref(),
        target_filter.as_deref(),
        require_empty_lock,
    ) {
        Ok(report) => {
            if json_out {
                let members_json: Vec<String> = report
                    .member_manifests_checked
                    .iter()
                    .map(|m| json_escape(m))
                    .collect();
                let targets_json: Vec<String> = report
                    .targets_checked
                    .iter()
                    .map(|t| json_escape(t))
                    .collect();
                println!(
                    "{{\"status\":\"ok\",\"toolchain\":{},\"lock_schema\":{},\"lock_foundation_rows\":{},\"members\":[{}],\"targets\":[{}],\"fixtures_verified\":{}}}",
                    json_escape(&report.toolchain_channel),
                    report.lock_schema,
                    report.lock_foundation_rows,
                    members_json.join(","),
                    targets_json.join(","),
                    report.fixture_digests_verified
                );
            } else {
                println!(
                    "check-scaffold: OK (toolchain={}, lock_schema={}, lock_rows={}, members={}, targets={:?}, fixtures_verified={})",
                    report.toolchain_channel,
                    report.lock_schema,
                    report.lock_foundation_rows,
                    report.member_manifests_checked.len(),
                    report.targets_checked,
                    report.fixture_digests_verified
                );
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            if json_out {
                println!(
                    "{{\"status\":\"rejected\",\"diagnostic\":{}}}",
                    json_escape(&err)
                );
            }
            eprintln!("check-scaffold: FAIL: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blake3_matches_reference_vectors() {
        assert_eq!(
            blake3::hex_digest(b""),
            "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"
        );
        assert_eq!(
            blake3::hex_digest(b"abc"),
            "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85"
        );
        let seq = |n: usize| -> Vec<u8> { (0..n).map(|i| (i % 251) as u8).collect() };
        assert_eq!(
            blake3::hex_digest(&seq(1024)),
            "42214739f095a406f3fc83deb889744ac00df831c10daa55189b5d121c855af7"
        );
        assert_eq!(
            blake3::hex_digest(&seq(1025)),
            "d00278ae47eb27b34faecf67b4fe263f82d5412916c1ffd97c8cb7fb814b8444"
        );
        assert_eq!(
            blake3::hex_digest(&seq(2048)),
            "e776b6028c7cd22a4d0ba182a8bf62205d2ef576467e838ed6f2529b85fba24a"
        );
        assert_eq!(
            blake3::hex_digest(&seq(2049)),
            "5f4d72f40d7a5f82b15ca2b2e44b1de3c2ef86c426c95c1af0b6879522563030"
        );
        assert_eq!(
            blake3::hex_digest(&seq(10240)),
            "dccc225642830d32489c56d1e65478fb790324dc9ebbcc0de9aaa64944e6fe7e"
        );
    }

    #[test]
    fn workspace_manifest_ok() {
        let skeleton = r#"
[workspace]
resolver = "3"
members = []

[workspace.package]
edition = "2024"
publish = false
"#;
        let (members, ws_pub_false) =
            validate_root_workspace_manifest_str(skeleton, "Cargo.toml").expect("empty workspace accepted");
        assert!(members.is_empty());
        assert!(ws_pub_false);
    }

    #[test]
    fn publish_true_rejected() {
        let member = r#"
[package]
name = "fpline-core"
version = "0.0.1"
edition = "2024"
publish = true
"#;
        let err = validate_package_manifest_str(
            member,
            "crates/fpline-core/Cargo.toml",
            true,
        )
        .expect_err("publish = true must be rejected");
        assert!(
            err.contains("crates/fpline-core/Cargo.toml"),
            "error must name offending manifest: {err}"
        );
        assert!(
            !err.contains("FPLINE-REF-"),
            "BD-001 is pre-product CI diagnostic, no FPLINE-REF code: {err}"
        );
    }

    #[test]
    fn toolchain_exact() {
        let good = r#"
[toolchain]
channel = "nightly-2026-08-31"
"#;
        assert_eq!(
            validate_toolchain_str(good, "rust-toolchain.toml").unwrap(),
            "nightly-2026-08-31"
        );

        let drifted = r#"
[toolchain]
channel = "nightly-2026-09-01"
"#;
        let err = validate_toolchain_str(drifted, "rust-toolchain.toml")
            .expect_err("drifted toolchain must be rejected");
        assert!(
            err.contains("nightly-2026-08-31"),
            "error must name expected toolchain: {err}"
        );
        assert!(
            err.contains("nightly-2026-09-01"),
            "error must name observed toolchain: {err}"
        );
        assert!(!err.contains("FPLINE-REF-"));
    }

    #[test]
    fn lock_schema_1_empty() {
        let ok_lock = "schema = 1\n";
        let (schema, rows) =
            validate_stack_lock_str(ok_lock, "franken-stack.lock", true).expect("schema 1 empty accepted");
        assert_eq!(schema, 1);
        assert_eq!(rows, 0);

        let wrong_schema = "schema = 2\n";
        let err = validate_stack_lock_str(wrong_schema, "franken-stack.lock", true)
            .expect_err("schema = 2 must be rejected");
        assert!(err.contains("schema = 2"));
        assert!(!err.contains("FPLINE-REF-"));

        let populated = "schema = 1\n\n[[foundation]]\nid = \"FD-RUST-00\"\n";
        let err_non_empty = validate_stack_lock_str(populated, "franken-stack.lock", true)
            .expect_err("non-empty lock must fail empty skeleton check");
        assert!(err_non_empty.contains("not_empty"));
    }

    #[test]
    fn profile_shell_scaffold_only() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask sits under workspace root");
        let shell_path = repo_root.join("data/fixtures/bd-001/build_profiles.toml");
        let shell = fs::read_to_string(&shell_path)
            .expect("BD-001 build_profiles.toml scaffold fixture must exist");
        let label = shell_path.display().to_string();

        // Pinned shell passes the BD-001 scaffold parse with 0 declared profiles.
        let info = validate_profile_shell_scaffold(&shell, &label)
            .expect("pinned schema-only build_profiles.toml must pass scaffold parse");
        assert_eq!(info.schema, 1);
        assert_eq!(info.declared_profiles, 0);

        // Presenting the exact same shell as a shipped profile manifest (BD-005 contract)
        // produces the `missing_profile` diagnostic.
        let err = validate_shipped_profiles_manifest(&shell, &label)
            .expect_err("schema-only shell must fail when presented as a shipped profile manifest");
        assert!(
            err.contains("missing_profile"),
            "expected missing_profile diagnostic, got: {err}"
        );
        assert!(!err.contains("FPLINE-REF-"));
    }

    #[test]
    fn fpipe_name_rejected() {
        let crate_manifest = r#"
[package]
name = "fpipe"
version = "0.0.1"
edition = "2024"
publish = false
"#;
        let err = validate_package_manifest_str(crate_manifest, "crates/fpipe/Cargo.toml", true)
            .expect_err("crate named fpipe must be rejected");
        assert!(err.contains("fpipe"));
        assert!(!err.contains("FPLINE-REF-"));

        let bin_manifest = r#"
[package]
name = "fpline-cli"
version = "0.0.1"
edition = "2024"
publish = false

[[bin]]
name = "fpipe"
path = "src/main.rs"
"#;
        let err_bin =
            validate_package_manifest_str(bin_manifest, "crates/fpline-cli/Cargo.toml", true)
                .expect_err("binary named fpipe must be rejected");
        assert!(err_bin.contains("fpipe"));
        assert!(!err_bin.contains("FPLINE-REF-"));
    }

    #[test]
    fn live_repo_scaffold_and_fixtures_clean() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask sits under workspace root");
        let fixture_dir = repo_root.join("data/fixtures/bd-001");
        let report = check_workspace_scaffold(repo_root, Some(&fixture_dir), None, false)
            .expect("live BD-001 workspace and fixtures must pass check-scaffold");
        assert_eq!(report.toolchain_channel, "nightly-2026-08-31");
        assert_eq!(report.lock_schema, 1);
        assert_eq!(report.lock_foundation_rows, 3);
        let lock_src = fs::read_to_string(repo_root.join("franken-stack.lock"))
            .expect("live franken-stack.lock must be readable");
        let stack_lock = crate::check_stack_lock::parse_stack_lock_toml(&lock_src)
            .expect("live franken-stack.lock must parse under FMT-LOCK-1");
        assert_eq!(stack_lock.schema, 1);
        let row_ids: Vec<&str> = stack_lock.rows.keys().map(String::as_str).collect();
        assert_eq!(
            row_ids,
            vec!["FD-AS-00", "FD-FSQL-00", "FD-RUST-00"],
            "live franken-stack.lock must contain exactly FD-RUST-00, FD-AS-00, and FD-FSQL-00"
        );
        let tc_src = fs::read_to_string(repo_root.join("rust-toolchain.toml"))
            .expect("live rust-toolchain.toml must be readable");
        let profiles_src = fs::read_to_string(repo_root.join("registries/build_profiles.toml"))
            .expect("live registries/build_profiles.toml must be readable");
        let stack_rep = crate::check_stack_lock::evaluate_stack_lock(
            &crate::check_stack_lock::StackCheckInput {
                stack_lock_src: &lock_src,
                toolchain_src: &tc_src,
                profiles_src: &profiles_src,
                profile_id: None,
                metadata_src: None,
                lock_bytes: None,
                inventory_src: None,
                receipt_src: None,
                fixture_root: None,
                as_of_date: Some("2026-11-30"),
                require_fresh: true,
                require_resolved_invocation: false,
            },
        );
        assert_eq!(
            stack_rep.exit_code(),
            0,
            "every live franken-stack.lock row must pass check-stack-lock: {:?}",
            stack_rep.diagnostics
        );
        assert_eq!(
            report.targets_checked,
            vec![
                "x86_64-unknown-linux-gnu".to_owned(),
                "aarch64-apple-darwin".to_owned(),
            ]
        );
        assert!(report.fixture_digests_verified >= 11);
    }
}
