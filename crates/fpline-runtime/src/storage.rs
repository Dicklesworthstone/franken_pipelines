//! Shared durable-publish helper and persistence contract (§39.3, BD-022 PR1, A-05, OPEN-SUB-13).
//!
//! This is the SOLE path by which new FMT-SEG-1 segment files (BD-023) and FMT-CAS-1
//! chunk/root files (BD-024) become durable on disk:
//! 1. Stage bytes under a temporary name in the target directory.
//! 2. Verify staged bytes (BLAKE3 or CRC32C).
//! 3. Flush the staged file (`File::sync_all` — `F_FULLFSYNC` on Darwin, `fsync` on Linux).
//! 4. Rename to the final name (preserving existing content if requested).
//! 5. Flush the containing directory (`dir.sync_all`).
//!
//! Any write, short-write, out-of-space, verification, file-flush, rename, or directory-flush
//! error returns `Err(PersistFault)` and NEVER yields a `DurableName`.

use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{self, Digest};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

/// A locked file or directory. Dropping it unlocks it, because closing it may not: a subprocess
/// that another thread is starting keeps a copy of the handle, and the lock with it, until it
/// runs its program.
#[derive(Debug)]
pub struct HeldLock(File);

impl HeldLock {
    /// Lock `file` for this holder alone, without waiting.
    ///
    /// # Errors
    /// Another holder has the lock, or the system refused it.
    pub fn exclusive(file: File) -> Result<Self, fs::TryLockError> {
        file.try_lock()?;
        Ok(Self(file))
    }

    /// Lock `file` together with other shared holders, without waiting.
    ///
    /// # Errors
    /// An exclusive holder has the lock, or the system refused it.
    pub fn shared(file: File) -> Result<Self, fs::TryLockError> {
        file.try_lock_shared()?;
        Ok(Self(file))
    }
}

impl std::ops::Deref for HeldLock {
    type Target = File;

    fn deref(&self) -> &File {
        &self.0
    }
}

impl Drop for HeldLock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

/// Durability class for a published file (§39.3).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum DurabilityClass {
    Durable,
    Checkpoint,
    Episodic,
}

impl DurabilityClass {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Durable => "Durable",
            Self::Checkpoint => "Checkpoint",
            Self::Episodic => "Episodic",
        }
    }

    pub const fn requires_full_sync(self) -> bool {
        matches!(self, Self::Durable | Self::Checkpoint)
    }
}

impl ClassifiedOutput for DurabilityClass {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Flush mechanism observed for a backend (§39.3, A-05).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum FlushMode {
    /// macOS `fcntl(F_FULLFSYNC)` via `File::sync_all()` + directory sync.
    DarwinFullFsync,
    /// Linux/Unix `fsync(2)` on staged file + `fsync(2)` on containing directory.
    PosixFsyncDir,
}

impl FlushMode {
    pub const fn for_current_target() -> Self {
        #[cfg(target_os = "macos")]
        {
            Self::DarwinFullFsync
        }
        #[cfg(not(target_os = "macos"))]
        {
            Self::PosixFsyncDir
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DarwinFullFsync => "darwin_f_fullfsync_and_dir_sync",
            Self::PosixFsyncDir => "posix_fsync_file_and_dir",
        }
    }
}

impl ClassifiedOutput for FlushMode {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// OPEN-SUB-13 support posture. Candidate evidence never grants deployment support
/// until a matching independent `GATE-TRENCH-LAB-01` qualification and support ADR exist.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum BackendSupportStatus {
    CandidateOnly,
}

impl BackendSupportStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CandidateOnly => "candidate_only_unsupported",
        }
    }
}

/// Immutable persistence backend manifest bound by digest into BD-023, BD-031, BD-046, BD-107.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BackendManifest {
    pub os: String,
    pub arch: String,
    pub filesystem_label: String,
    pub flush_mode: FlushMode,
    pub support_status: BackendSupportStatus,
}

impl BackendManifest {
    pub fn current(filesystem_label: impl Into<String>) -> Self {
        Self {
            os: std::env::consts::OS.to_owned(),
            arch: std::env::consts::ARCH.to_owned(),
            filesystem_label: filesystem_label.into(),
            flush_mode: FlushMode::for_current_target(),
            support_status: BackendSupportStatus::CandidateOnly,
        }
    }

    pub fn canonical_bytes(&self) -> Vec<u8> {
        format!(
            "schema=1\nos={}\narch={}\nfilesystem={}\nflush_mode={}\nsupport_status={}\n",
            self.os,
            self.arch,
            self.filesystem_label,
            self.flush_mode.as_str(),
            self.support_status.as_str()
        )
        .into_bytes()
    }

    pub fn digest(&self) -> Digest {
        hash::hash(&self.canonical_bytes())
    }
}

impl ClassifiedOutput for BackendManifest {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Pinned owner support-ADR reference for `BDF-004` / `OPEN-SUB-13` backend admission.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SupportAdrRef {
    pub adr_id: String,
    pub qualified_manifest_digest: Digest,
    pub is_m1_gate_trench_lab_01: bool,
}

/// Pure `BDF-004` / `OPEN-SUB-13` backend deployment support admission gate.
///
/// Deployment status remains `"unsupported"` unless `evidence_manifest_digest` matches
/// `target.digest()`, the evidence is an independent M1 `GATE-TRENCH-LAB-01` qualification
/// (not an M0 rehearsal), and a matching non-empty support ADR names the exact manifest.
fn is_clean_support_token(s: &str) -> bool {
    !s.is_empty()
        && s == s.trim()
        && s.bytes().all(|b| b > 0x20 && b != 0x7f)
}

#[must_use]
pub fn admit_backend_support(
    target: &BackendManifest,
    evidence_manifest_digest: Digest,
    evidence_is_m0_rehearsal: bool,
    adr: Option<&SupportAdrRef>,
) -> (&'static str, &'static str) {
    if !is_clean_support_token(&target.os)
        || !is_clean_support_token(&target.arch)
        || !is_clean_support_token(&target.filesystem_label)
    {
        return ("unsupported", "invalid_manifest_field");
    }
    if target.digest() != evidence_manifest_digest {
        return ("unsupported", "manifest_digest_mismatch");
    }
    if evidence_is_m0_rehearsal {
        return ("unsupported", "m0_rehearsal_cannot_close_m1_gate");
    }
    match adr {
        None => ("unsupported", "missing_support_adr"),
        Some(a) if !is_clean_support_token(&a.adr_id) => ("unsupported", "invalid_adr_id"),
        Some(a) if !a.is_m1_gate_trench_lab_01 => ("unsupported", "adr_not_m1_gate_qualified"),
        Some(a) if a.qualified_manifest_digest != target.digest() => {
            ("unsupported", "adr_cites_different_backend")
        }
        Some(_) => ("supported", "qualified"),
    }
}

/// Integrity verification applied to staged bytes before file flush and rename.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IntegrityCheck {
    Blake3(Digest),
    Crc32c(u32),
}

impl IntegrityCheck {
    pub fn verify(self, bytes: &[u8]) -> Result<(), PersistFault> {
        match self {
            Self::Blake3(expected) => {
                let observed = hash::hash(bytes);
                if observed == expected {
                    Ok(())
                } else {
                    Err(PersistFault::VerificationFailed {
                        detail: format!("BLAKE3 mismatch: expected {expected}, observed {observed}"),
                    })
                }
            }
            Self::Crc32c(expected) => {
                let observed = crc32c_portable(bytes);
                if observed == expected {
                    Ok(())
                } else {
                    Err(PersistFault::VerificationFailed {
                        detail: format!(
                            "CRC32C mismatch: expected {expected:08x}, observed {observed:08x}"
                        ),
                    })
                }
            }
        }
    }
}

/// Portable Castagnoli CRC32C matching `fpline-formats::frame::crc32c`.
pub fn crc32c_portable(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = 0_u32.wrapping_sub(crc & 1);
            crc = (crc >> 1) ^ (0x82f6_3b78 & mask);
        }
    }
    !crc
}

/// Proof token returned ONLY after all 5 durability steps succeed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DurableName {
    pub path: PathBuf,
    pub bytes_written: usize,
    pub blake3: Digest,
    pub class: DurabilityClass,
    pub flush_mode: FlushMode,
    pub preserved_existing: bool,
}

impl ClassifiedOutput for DurableName {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Persistence fault returned whenever any step of `publish_durable` fails.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PersistFault {
    InvalidPath { detail: String },
    WriteError { detail: String },
    ShortWrite { expected: usize, written: usize },
    OutOfSpace { detail: String },
    VerificationFailed { detail: String },
    FileFlushFailed { detail: String },
    RenameFailed { detail: String },
    DirFlushFailed { detail: String },
    UnlinkFailed { detail: String },
}

impl fmt::Display for PersistFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPath { detail } => write!(f, "invalid durable path: {detail}"),
            Self::WriteError { detail } => write!(f, "stage write failed: {detail}"),
            Self::ShortWrite { expected, written } => {
                write!(f, "short write: expected {expected} bytes, wrote {written}")
            }
            Self::OutOfSpace { detail } => write!(f, "out of space: {detail}"),
            Self::VerificationFailed { detail } => write!(f, "staged verification failed: {detail}"),
            Self::FileFlushFailed { detail } => write!(f, "file flush failed: {detail}"),
            Self::RenameFailed { detail } => write!(f, "atomic rename failed: {detail}"),
            Self::DirFlushFailed { detail } => write!(f, "directory flush failed: {detail}"),
            Self::UnlinkFailed { detail } => write!(f, "unlink failed: {detail}"),
        }
    }
}

impl std::error::Error for PersistFault {}

impl ClassifiedOutput for PersistFault {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Minimal filesystem seam so production OS I/O and fault-injecting test shims execute the
/// identical 5-step publication algorithm.
pub trait DurableFs {
    fn flush_mode(&self) -> FlushMode;
    fn exists(&self, path: &Path) -> bool;
    /// Returns `true` if any directory entry (including symlinks, FIFOs, sockets, or dirs) exists at `path`.
    /// Concurrent or OS-backed implementations MUST override this (default delegates to `exists` for single-threaded shims).
    fn path_present(&self, path: &Path) -> bool {
        self.exists(path)
    }
    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>, PersistFault>;
    /// Read at most `max_bytes`, refusing an oversized file. The default keeps
    /// existing filesystem adapters source-compatible; production adapters must
    /// enforce the bound during the read, as `OsDurableFs` does below.
    fn read_bytes_bounded(&self, path: &Path, max_bytes: usize) -> Result<Vec<u8>, PersistFault> {
        let bytes = self.read_bytes(path)?;
        if bytes.len() > max_bytes {
            return Err(PersistFault::VerificationFailed {
                detail: format!("file `{}` exceeds {max_bytes}-byte read limit", path.display()),
            });
        }
        Ok(bytes)
    }
    fn write_temp(&mut self, temp_path: &Path, bytes: &[u8]) -> Result<usize, PersistFault>;
    /// Exclusive temp-file write returning `Ok(None)` specifically on `AlreadyExists` without deleting the existing file.
    /// Concurrent or OS-backed implementations MUST override this with atomic `O_CREAT | O_EXCL` (`create_new(true)`).
    fn write_temp_exclusive(&mut self, temp_path: &Path, bytes: &[u8]) -> Result<Option<usize>, PersistFault> {
        if self.path_present(temp_path) {
            return Ok(None);
        }
        match self.write_temp(temp_path, bytes) {
            Ok(n) => Ok(Some(n)),
            Err(err) => {
                // Single-threaded in-memory shims may leave partial bytes on injected faults;
                // never delete an entry that failed specifically with AlreadyExists.
                let already_exists = matches!(
                    &err,
                    PersistFault::WriteError { detail } if {
                        let lc = detail.to_ascii_lowercase();
                        let mut clauses: Vec<(usize, &str, Option<char>)> = Vec::new();
                        let mut start = 0usize;
                        let mut in_quote = false;
                        let lc_bytes = lc.as_bytes();
                        for (i, ch) in lc.char_indices() {
                            if ch == '"' {
                                let bs = lc_bytes[..i].iter().rev().take_while(|&&x| x == b'\\').count();
                                if bs % 2 == 0 {
                                    in_quote = !in_quote;
                                }
                            } else if ch == '\n' || (!in_quote && matches!(ch, ':' | ';' | ',')) {
                                clauses.push((start, &lc[start..i], Some(ch)));
                                start = i + ch.len_utf8();
                                if ch == '\n' {
                                    in_quote = false;
                                }
                            }
                        }
                        clauses.push((start, &lc[start..], None));
                        fn unescaped_quote_count(bytes: &[u8]) -> usize {
                            let mut count = 0usize;
                            for (idx, &b) in bytes.iter().enumerate() {
                                if b == b'"' {
                                    let bs = bytes[..idx].iter().rev().take_while(|&&x| x == b'\\').count();
                                    if bs % 2 == 0 {
                                        count += 1;
                                    }
                                }
                            }
                            count
                        }
                        fn is_delim(c: char) -> bool {
                            c.is_ascii_whitespace()
                                || matches!(
                                    c,
                                    '(' | ')' | '[' | ']' | '{' | '}' | '"' | '<' | '>'
                                )
                        }
                        fn clean_tok(s: &str) -> &str {
                            s.trim_matches('\'')
                                .trim_end_matches(['.', '!', '?', ':', ';', ','])
                                .trim_matches('\'')
                        }
                        let is_neg = |w: &str| {
                            matches!(
                                w,
                                "no" | "not"
                                    | "without"
                                    | "never"
                                    | "doesn't"
                                    | "don't"
                                    | "isn't"
                                    | "!="
                                    | "!=="
                            )
                        };
                        let is_false_val = |w: &str| matches!(w, "no" | "false" | "0");
                        let is_true_val = |w: &str| matches!(w, "yes" | "true" | "1");
                        clauses.iter().enumerate().any(|(ci, &(c_off, clause, sep))| {
                            let mut toks: Vec<(&str, bool)> = Vec::new();
                            let mut p = 0usize;
                            while p < clause.len() {
                                let ch = clause[p..].chars().next().unwrap();
                                if is_delim(ch) {
                                    p += ch.len_utf8();
                                    continue;
                                }
                                let tok_start = p;
                                while p < clause.len() {
                                    let c = clause[p..].chars().next().unwrap();
                                    if is_delim(c) {
                                        break;
                                    }
                                    p += c.len_utf8();
                                }
                                let t = &clause[tok_start..p];
                                let trimmed = t.trim_matches('\'');
                                if !trimmed.is_empty()
                                    && trimmed.chars().all(|c| matches!(c, '.' | '!' | '?'))
                                {
                                    let prev_ch = clause[..tok_start].chars().next_back();
                                    let after_closer = match prev_ch {
                                        Some(')' | ']' | '}' | '>') => true,
                                        Some('"') => {
                                            let quote_pos = c_off + tok_start - 1;
                                            let bs = lc.as_bytes()[..quote_pos]
                                                .iter()
                                                .rev()
                                                .take_while(|&&x| x == b'\\')
                                                .count();
                                            if bs % 2 == 0 {
                                                let line_start = lc.as_bytes()[..c_off + tok_start]
                                                    .iter()
                                                    .rposition(|&b| b == b'\n')
                                                    .map_or(0, |p| p + 1);
                                                let q = unescaped_quote_count(&lc.as_bytes()[line_start..c_off + tok_start]);
                                                q > 0 && q.is_multiple_of(2)
                                            } else {
                                                false
                                            }
                                        }
                                        _ => false,
                                    };
                                    if trimmed == "!" && !after_closer {
                                        toks.push(("!", false));
                                    } else if after_closer
                                        && let Some(last) = toks.last_mut()
                                    {
                                        last.1 = true;
                                    }
                                    continue;
                                }
                                let ends_sent =
                                    trimmed.ends_with(['.', '!', '?']);
                                let w = clean_tok(t);
                                if !w.is_empty() {
                                    toks.push((w, ends_sent));
                                }
                            }
                            let next_colon_false = sep == Some(':')
                                && clauses.get(ci + 1).is_some_and(|&(_, nxt, _)| {
                                    let mut it = nxt
                                        .split(is_delim)
                                        .map(clean_tok)
                                        .filter(|w| !w.is_empty());
                                    matches!((it.next(), it.next()), (Some(v), None) if is_false_val(v))
                                });
                            (0..toks.len()).any(|i| {
                                let (w, ends_sent) = toks[i];
                                let m_end = if matches!(
                                    w,
                                    "eexist" | "alreadyexists" | "already_exists"
                                ) || w.split_once('=').is_some_and(|(lhs_raw, rhs)| {
                                    let lhs_t = lhs_raw.trim_matches('\'');
                                    let negated = lhs_t.ends_with('!') || lhs_t.starts_with('!');
                                    let lhs = clean_tok(lhs_raw);
                                    let rhs = rhs.trim_start_matches('=');
                                    !negated
                                        && !lhs.is_empty()
                                        && matches!(
                                            clean_tok(rhs),
                                            "eexist" | "alreadyexists" | "already_exists"
                                        )
                                }) {
                                    i + 1
                                } else if !ends_sent
                                    && i + 1 < toks.len()
                                    && matches!(
                                        (w, toks[i + 1].0),
                                        ("file", "exists") | ("already", "exists")
                                    )
                                {
                                    i + 2
                                } else {
                                    return false;
                                };
                                let mut prev_neg = false;
                                for k in (i.saturating_sub(3)..i).rev() {
                                    if toks[k].1 {
                                        break;
                                    }
                                    let kt = toks[k].0;
                                    let neg_assign_prefix = k + 1 == i
                                        && (kt.ends_with("!=")
                                            || kt.ends_with("!==")
                                            || (kt.starts_with('!') && kt.ends_with('=')));
                                    let bang_negates_target = kt == "!"
                                        && (k + 1 == i
                                            || toks[k + 1..i].iter().enumerate().all(|(rel, &(mid, _))| {
                                                matches!(mid, "=" | "==" | "===")
                                                    || mid.ends_with('=')
                                                    || (rel + 1 < i - (k + 1)
                                                        && mid.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                                                        && matches!(toks[k + 2 + rel].0, "=" | "==" | "==="))
                                            }));
                                    if bang_negates_target || neg_assign_prefix || is_neg(kt) {
                                        prev_neg = true;
                                        break;
                                    }
                                }
                                let trail_eq_false = !toks[m_end - 1].1
                                    && toks.get(m_end).is_some_and(|&(nxt, _)| {
                                        (matches!(nxt, "=" | "==" | "===")
                                            && toks
                                                .get(m_end + 1)
                                                .is_some_and(|&(v, _)| is_false_val(v)))
                                            || nxt
                                                .strip_prefix("===")
                                                .or_else(|| nxt.strip_prefix("=="))
                                                .or_else(|| nxt.strip_prefix('='))
                                                .is_some_and(|v| is_false_val(clean_tok(v)))
                                            || (matches!(nxt, "!=" | "!==")
                                                && toks
                                                    .get(m_end + 1)
                                                    .is_some_and(|&(v, _)| is_true_val(v)))
                                            || nxt
                                                .strip_prefix("!==")
                                                .or_else(|| nxt.strip_prefix("!="))
                                                .is_some_and(|v| is_true_val(clean_tok(v)))
                                    });
                                let trail_colon_false = m_end == toks.len() && next_colon_false;
                                !prev_neg && !trail_eq_false && !trail_colon_false
                            })
                        })
                    }
                );
                if already_exists {
                    return Ok(None);
                }
                if self.path_present(temp_path) {
                    let _ = self.remove_file(temp_path);
                }
                Err(err)
            }
        }
    }
    /// Optional preflight validating `dir` before staging/renaming/unlinking.
    /// Virtual test `DurableFs` implementations inherit the no-op default; `OsDurableFs`
    /// rejects empty, parent-traversal (`..`), symlink, and non-directory targets upfront.
    fn check_dir(&self, _dir: &Path) -> Result<(), PersistFault> {
        Ok(())
    }
    fn flush_file(&mut self, temp_path: &Path, mode: FlushMode) -> Result<(), PersistFault>;
    /// Re-establish durability for a name won by another publication. OS
    /// implementations should check and sync the same open file description.
    fn verify_and_flush_existing(
        &mut self,
        path: &Path,
        bytes: &[u8],
        check: IntegrityCheck,
        mode: FlushMode,
    ) -> Result<(), PersistFault> {
        let existing = self.read_bytes_bounded(path, bytes.len())?;
        verify_existing(path, &existing, bytes, check)?;
        self.flush_file(path, mode)
    }
    fn rename(&mut self, from: &Path, to: &Path) -> Result<(), PersistFault>;
    /// Atomically publish `from` to `to` only if `to` does not exist (`Ok(false)` on `AlreadyExists`, never overwriting).
    /// Concurrent or OS-backed implementations MUST override this atomically (e.g., `hard_link` + `remove_file`).
    fn link_exclusive(&mut self, from: &Path, to: &Path) -> Result<bool, PersistFault> {
        if self.path_present(to) {
            return Ok(false);
        }
        self.rename(from, to)?;
        Ok(true)
    }
    fn flush_dir(&mut self, dir: &Path, mode: FlushMode) -> Result<(), PersistFault>;
    fn remove_file(&mut self, path: &Path) -> Result<(), PersistFault>;
}

/// Real OS durable filesystem implementation (`#![forbid(unsafe_code)]`).
///
/// On Darwin (`target_os = "macos"`), Rust's `File::sync_all()` issues `fcntl(F_FULLFSYNC)`.
/// On Linux/Unix, `File::sync_all()` issues `fsync(2)`.
#[derive(Debug, Default)]
pub struct OsDurableFs {
    staged_files: std::collections::BTreeMap<PathBuf, File>,
}

/// Canonical prefix on `PersistFault::VerificationFailed` when `preserve_existing`
/// finds an already-published final file that fails `IntegrityCheck` or digest parity.
pub const EXISTING_DURABLE_FILE_PREFIX: &str = "existing durable file ";

fn verify_existing(
    path: &Path,
    existing: &[u8],
    bytes: &[u8],
    check: IntegrityCheck,
) -> Result<(), PersistFault> {
    check.verify(existing).map_err(|e| PersistFault::VerificationFailed {
        detail: format!("{EXISTING_DURABLE_FILE_PREFIX}`{}` failed check: {e}", path.display()),
    })?;
    // CRC32C alone is not an identity check. Require the exact candidate bytes.
    if existing != bytes {
        return Err(PersistFault::VerificationFailed {
            detail: format!(
                "{EXISTING_DURABLE_FILE_PREFIX}`{}` disagrees with candidate digest",
                path.display()
            ),
        });
    }
    Ok(())
}

impl OsDurableFs {
    pub fn new() -> Self {
        Self::default()
    }

    /// Read a regular file (never following symlinks or blocking on FIFOs via `O_NOFOLLOW | O_NONBLOCK`
    /// plus `fstat` `(dev, ino)` verification, and rejecting empty, trailing `/` / `/.`, or `..`
    /// traversal paths) with an explicit maximum byte cap.
    pub fn read_bytes_bounded(&self, path: &Path, max_bytes: usize) -> Result<Vec<u8>, PersistFault> {
        self.read_bytes_inner(path, Some(max_bytes), false)
            .and_then(|opt| {
                opt.ok_or_else(|| PersistFault::VerificationFailed {
                    detail: format!("failed stating file `{}`: not found", path.display()),
                })
            })
    }

    /// Return the same bounded regular-file bytes whose SHA-256 was checked.
    /// Never reopen the path between verification and parsing.
    pub fn read_sha256_pinned(
        &self,
        path: &Path,
        max_bytes: usize,
        expected: &str,
    ) -> Result<Vec<u8>, PersistFault> {
        let bytes = self.read_bytes_bounded(path, max_bytes)?;
        if Digest::from_bytes(hash::sha256_bytes(&bytes)).to_hex() != expected {
            return Err(PersistFault::VerificationFailed {
                detail: "file SHA-256 does not match the supplied digest".into(),
            });
        }
        Ok(bytes)
    }

    /// Read a regular file (rejecting symlinks/FIFOs via `O_NOFOLLOW | O_NONBLOCK` + `(dev, ino)`
    /// and rejecting trailing `/`, `/.`, empty paths, or `..` traversal so dangling symlinks cannot
    /// resolve to `NotFound`), returning `Ok(None)` solely on `symlink_metadata`/`open` `NotFound`.
    pub fn read_bytes_opt(&self, path: &Path) -> Result<Option<Vec<u8>>, PersistFault> {
        self.read_bytes_inner(path, None, true)
    }

    /// Bounded variant of [`Self::read_bytes_opt`] refusing files larger than `max_bytes`.
    pub fn read_bytes_bounded_opt(
        &self,
        path: &Path,
        max_bytes: usize,
    ) -> Result<Option<Vec<u8>>, PersistFault> {
        self.read_bytes_inner(path, Some(max_bytes), true)
    }

    fn read_bytes_inner(
        &self,
        path: &Path,
        max_bytes: Option<usize>,
        allow_missing: bool,
    ) -> Result<Option<Vec<u8>>, PersistFault> {
        let Some((file, len)) = Self::open_regular(path, allow_missing, false)? else {
            return Ok(None);
        };
        Self::read_open_file(path, &file, len, max_bytes).map(Some)
    }

    fn open_regular(
        path: &Path,
        allow_missing: bool,
        writable: bool,
    ) -> Result<Option<(File, u64)>, PersistFault> {
        let raw = path.as_os_str().as_encoded_bytes();
        #[cfg(windows)]
        let bad_win_suffix = raw.ends_with(b"\\") || raw.ends_with(b"\\.");
        #[cfg(not(windows))]
        let bad_win_suffix = false;
        let bad_syntax = raw.is_empty()
            || raw == b"."
            || raw.ends_with(b"/")
            || raw.ends_with(b"/.")
            || bad_win_suffix
            || path.file_name().is_none()
            || path
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir));
        if bad_syntax {
            return Err(PersistFault::VerificationFailed {
                detail: format!("refusing non-file or traversal path `{}`", path.display()),
            });
        }
        let sm = match fs::symlink_metadata(path) {
            Err(e) if allow_missing && e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => {
                return Err(PersistFault::VerificationFailed {
                    detail: format!("failed stating file `{}`: {e}", path.display()),
                });
            }
            Ok(m) => m,
        };
        if sm.file_type().is_symlink() || !sm.file_type().is_file() {
            return Err(PersistFault::VerificationFailed {
                detail: format!("refusing symlink or non-regular file `{}`", path.display()),
            });
        }
        let mut opts = OpenOptions::new();
        opts.read(true).write(writable);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            let flags = unix_nofollow_nonblock_flags();
            if flags != 0 {
                opts.custom_flags(flags);
            }
        }
        let file = match opts.open(path) {
            Err(e) if allow_missing && e.kind() == io::ErrorKind::NotFound => {
                #[cfg(not(unix))]
                if let Ok(after) = fs::symlink_metadata(path) {
                    if after.file_type().is_symlink() || !after.file_type().is_file() {
                        return Err(PersistFault::VerificationFailed {
                            detail: format!("refusing symlink or non-regular file `{}`", path.display()),
                        });
                    }
                    return Err(PersistFault::VerificationFailed {
                        detail: format!("file identity changed during open of `{}`", path.display()),
                    });
                }
                return Ok(None);
            }
            Err(e) => {
                return Err(PersistFault::VerificationFailed {
                    detail: format!("failed opening regular file `{}`: {e}", path.display()),
                });
            }
            Ok(f) => f,
        };
        let fm = file.metadata().map_err(|e| PersistFault::VerificationFailed {
            detail: format!("failed fstat on `{}`: {e}", path.display()),
        })?;
        if !fm.file_type().is_file() {
            return Err(PersistFault::VerificationFailed {
                detail: format!("refusing non-regular file `{}`", path.display()),
            });
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if (sm.dev(), sm.ino()) != (fm.dev(), fm.ino()) {
                return Err(PersistFault::VerificationFailed {
                    detail: format!("file identity changed during open of `{}`", path.display()),
                });
            }
        }
        Ok(Some((file, fm.len())))
    }

    fn read_open_file(
        path: &Path,
        mut file: &File,
        len: u64,
        max_bytes: Option<usize>,
    ) -> Result<Vec<u8>, PersistFault> {
        let mut buf = Vec::new();
        if let Some(cap) = max_bytes {
            if len > cap as u64 {
                return Err(PersistFault::VerificationFailed {
                    detail: format!("file `{}` exceeds {cap}-byte cap", path.display()),
                });
            }
            file.take((cap as u64).saturating_add(1))
                .read_to_end(&mut buf)
                .map_err(|e| PersistFault::VerificationFailed {
                    detail: format!("failed reading file `{}`: {e}", path.display()),
                })?;
            if buf.len() > cap {
                return Err(PersistFault::VerificationFailed {
                    detail: format!("file `{}` grew past {cap}-byte cap", path.display()),
                });
            }
        } else {
            file.read_to_end(&mut buf)
                .map_err(|e| PersistFault::VerificationFailed {
                    detail: format!("failed reading file `{}`: {e}", path.display()),
                })?;
        }
        Ok(buf)
    }

    fn verify_name(path: &Path, file: &File) -> Result<(), PersistFault> {
        let changed = || PersistFault::VerificationFailed {
            detail: format!("file identity changed before publication of `{}`", path.display()),
        };
        let entry = fs::symlink_metadata(path).map_err(|_| changed())?;
        if !entry.is_file() {
            return Err(changed());
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let opened = file.metadata().map_err(|_| changed())?;
            if (entry.dev(), entry.ino()) != (opened.dev(), opened.ino()) {
                return Err(changed());
            }
        }
        #[cfg(not(unix))]
        let _ = file;
        Ok(())
    }

    fn open_for_sync(path: &Path) -> Result<(File, u64), PersistFault> {
        Self::open_regular(path, false, true)?.ok_or_else(|| PersistFault::FileFlushFailed {
            detail: format!("no file to sync at `{}`", path.display()),
        })
    }

    fn sync_named_file(path: &Path, file: &File) -> Result<(), PersistFault> {
        file.sync_all().map_err(|e| PersistFault::FileFlushFailed {
            detail: e.to_string(),
        })?;
        Self::verify_name(path, file)
    }

    fn check_staged_name(&self, path: &Path) -> Result<(), PersistFault> {
        if let Some(file) = self.staged_files.get(path) {
            Self::verify_name(path, file)?;
        }
        Ok(())
    }

    fn classify_io(err: io::Error, default_write: bool) -> PersistFault {
        if err.kind() == io::ErrorKind::StorageFull {
            return PersistFault::OutOfSpace {
                detail: err.to_string(),
            };
        }
        if default_write {
            PersistFault::WriteError {
                detail: err.to_string(),
            }
        } else {
            PersistFault::FileFlushFailed {
                detail: err.to_string(),
            }
        }
    }
}

impl DurableFs for OsDurableFs {
    fn flush_mode(&self) -> FlushMode {
        FlushMode::for_current_target()
    }

    fn exists(&self, path: &Path) -> bool {
        fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_file())
    }

    fn path_present(&self, path: &Path) -> bool {
        fs::symlink_metadata(path).is_ok()
    }

    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>, PersistFault> {
        self.read_bytes_inner(path, None, false).and_then(|opt| {
            opt.ok_or_else(|| PersistFault::VerificationFailed {
                detail: format!("failed stating file `{}`: not found", path.display()),
            })
        })
    }

    fn read_bytes_bounded(&self, path: &Path, max_bytes: usize) -> Result<Vec<u8>, PersistFault> {
        self.read_bytes_inner(path, Some(max_bytes), false).and_then(|opt| {
            opt.ok_or_else(|| PersistFault::VerificationFailed {
                detail: format!("failed stating file `{}`: not found", path.display()),
            })
        })
    }

    fn write_temp(&mut self, temp_path: &Path, bytes: &[u8]) -> Result<usize, PersistFault> {
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .read(true)
            .open(temp_path)
            .map_err(|e| Self::classify_io(e, true))?;
        if let Err(e) = file.write_all(bytes) {
            drop(file);
            let _ = fs::remove_file(temp_path);
            return Err(Self::classify_io(e, true));
        }
        self.staged_files.insert(temp_path.to_path_buf(), file);
        Ok(bytes.len())
    }

    fn write_temp_exclusive(&mut self, temp_path: &Path, bytes: &[u8]) -> Result<Option<usize>, PersistFault> {
        let mut file = match OpenOptions::new()
            .create_new(true)
            .write(true)
            .read(true)
            .open(temp_path)
        {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Ok(None),
            Err(e) => return Err(Self::classify_io(e, true)),
        };
        if let Err(e) = file.write_all(bytes) {
            drop(file);
            let _ = fs::remove_file(temp_path);
            return Err(Self::classify_io(e, true));
        }
        self.staged_files.insert(temp_path.to_path_buf(), file);
        Ok(Some(bytes.len()))
    }

    fn flush_file(&mut self, path: &Path, _mode: FlushMode) -> Result<(), PersistFault> {
        if let Some(file) = self.staged_files.get(path) {
            return Self::sync_named_file(path, file);
        }
        let (file, _) = Self::open_for_sync(path)?;
        Self::sync_named_file(path, &file)
    }

    fn verify_and_flush_existing(
        &mut self,
        path: &Path,
        bytes: &[u8],
        check: IntegrityCheck,
        _mode: FlushMode,
    ) -> Result<(), PersistFault> {
        let (file, len) = Self::open_for_sync(path)?;
        let existing = Self::read_open_file(path, &file, len, Some(bytes.len()))?;
        verify_existing(path, &existing, bytes, check)?;
        Self::sync_named_file(path, &file)
    }

    fn rename(&mut self, from: &Path, to: &Path) -> Result<(), PersistFault> {
        self.check_staged_name(from)?;
        fs::rename(from, to).map_err(|e| PersistFault::RenameFailed {
            detail: e.to_string(),
        })?;
        if let Some(file) = self.staged_files.remove(from) {
            Self::verify_name(to, &file)?;
        }
        Ok(())
    }

    fn link_exclusive(&mut self, from: &Path, to: &Path) -> Result<bool, PersistFault> {
        self.check_staged_name(from)?;
        match fs::hard_link(from, to) {
            Ok(()) => {
                if let Some(file) = self.staged_files.remove(from) {
                    // The link already exists. Route a name change through
                    // the post-link error path so the caller syncs the directory
                    // and never retries cleanup on a different inode.
                    Self::verify_name(to, &file)
                        .and_then(|()| Self::verify_name(from, &file))
                        .map_err(|e| PersistFault::UnlinkFailed { detail: e.to_string() })?;
                }
                if let Err(e) = fs::remove_file(from)
                    && e.kind() != io::ErrorKind::NotFound
                {
                    return Err(PersistFault::UnlinkFailed {
                        detail: format!(
                            "hard-linked `{}` to `{}` but failed removing staging link: {e}",
                            from.display(),
                            to.display()
                        ),
                    });
                }
                Ok(true)
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(false),
            Err(e) => Err(PersistFault::RenameFailed {
                detail: e.to_string(),
            }),
        }
    }

    fn check_dir(&self, dir: &Path) -> Result<(), PersistFault> {
        if dir.as_os_str().is_empty()
            || dir
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err(PersistFault::InvalidPath {
                detail: format!("refusing empty or parent-traversal directory `{}`", dir.display()),
            });
        }
        let norm: PathBuf = dir.components().collect();
        match fs::symlink_metadata(&norm) {
            Ok(sm) if !sm.file_type().is_symlink() && sm.file_type().is_dir() => Ok(()),
            Ok(_) => Err(PersistFault::InvalidPath {
                detail: format!("refusing symlink or non-directory `{}`", norm.display()),
            }),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(PersistFault::InvalidPath {
                detail: format!("stat directory `{}`: {e}", norm.display()),
            }),
        }
    }

    fn flush_dir(&mut self, dir: &Path, _mode: FlushMode) -> Result<(), PersistFault> {
        if dir.as_os_str().is_empty()
            || dir
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err(PersistFault::DirFlushFailed {
                detail: format!("refusing empty or parent-traversal directory `{}`", dir.display()),
            });
        }
        let norm: PathBuf = dir.components().collect();
        let sm = fs::symlink_metadata(&norm).map_err(|e| PersistFault::DirFlushFailed {
            detail: e.to_string(),
        })?;
        if sm.file_type().is_symlink() || !sm.file_type().is_dir() {
            return Err(PersistFault::DirFlushFailed {
                detail: format!("refusing symlink or non-directory `{}`", norm.display()),
            });
        }
        let mut opts = OpenOptions::new();
        opts.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            let flags = unix_nofollow_nonblock_flags();
            if flags != 0 {
                opts.custom_flags(flags);
            }
        }
        let handle = opts.open(&norm).map_err(|e| PersistFault::DirFlushFailed {
            detail: e.to_string(),
        })?;
        let fm = handle.metadata().map_err(|e| PersistFault::DirFlushFailed {
            detail: e.to_string(),
        })?;
        if !fm.file_type().is_dir() {
            return Err(PersistFault::DirFlushFailed {
                detail: format!("refusing non-directory `{}`", norm.display()),
            });
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if (sm.dev(), sm.ino()) != (fm.dev(), fm.ino()) {
                return Err(PersistFault::DirFlushFailed {
                    detail: format!("directory identity changed during open of `{}`", norm.display()),
                });
            }
        }
        handle.sync_all().map_err(|e| PersistFault::DirFlushFailed {
            detail: e.to_string(),
        })
    }

    fn remove_file(&mut self, path: &Path) -> Result<(), PersistFault> {
        if let Some(file) = self.staged_files.remove(path) {
            Self::verify_name(path, &file)?;
        }
        fs::remove_file(path).map_err(|e| PersistFault::UnlinkFailed {
            detail: e.to_string(),
        })
    }
}

use std::sync::atomic::{AtomicU64, Ordering};

static STAGE_NONCE: AtomicU64 = AtomicU64::new(1);

fn validate_final_name(final_name: &str) -> Result<(), PersistFault> {
    if final_name.is_empty()
        || final_name == "."
        || final_name == ".."
        || final_name.contains('/')
        || final_name.contains('\\')
        || final_name.contains('\0')
    {
        return Err(PersistFault::InvalidPath {
            detail: format!("unsafe final file name `{final_name}`"),
        });
    }
    Ok(())
}

/// Publish bytes durably using the real OS filesystem.
pub fn publish_durable(
    dir: &Path,
    final_name: &str,
    bytes: &[u8],
    check: IntegrityCheck,
    class: DurabilityClass,
    preserve_existing: bool,
) -> Result<DurableName, PersistFault> {
    let mut fs = OsDurableFs::new();
    publish_durable_with_fs(&mut fs, dir, final_name, bytes, check, class, preserve_existing)
}

/// Publish bytes durably through an explicit `DurableFs` implementation.
///
/// Order of operations is strictly:
/// 1. `write_temp`
/// 2. `read_bytes_bounded` + `check.verify`
/// 3. `flush_file` (Darwin `F_FULLFSYNC` / Linux `fsync`)
/// 4. `rename`
/// 5. `flush_dir`
pub fn publish_durable_with_fs<F: DurableFs>(
    fs: &mut F,
    dir: &Path,
    final_name: &str,
    bytes: &[u8],
    check: IntegrityCheck,
    class: DurabilityClass,
    preserve_existing: bool,
) -> Result<DurableName, PersistFault> {
    validate_final_name(final_name)?;
    fs.check_dir(dir)?;
    let final_path = dir.join(final_name);
    let expected_blake3 = hash::hash(bytes);
    let flush_mode = fs.flush_mode();

    // Both an existing name and a peer winning the hard-link race require
    // their own file + directory sync. Flushing our losing inode proves
    // nothing about the bytes installed by a peer.
    let preserve = |fs: &mut F| -> Result<DurableName, PersistFault> {
        fs.verify_and_flush_existing(&final_path, bytes, check, flush_mode)?;
        fs.flush_dir(dir, flush_mode)?;
        Ok(DurableName {
            path: final_path.clone(),
            bytes_written: bytes.len(),
            blake3: expected_blake3,
            class,
            flush_mode,
            preserved_existing: true,
        })
    };
    if preserve_existing && fs.path_present(&final_path) {
        return preserve(fs);
    }

    let suffix = &expected_blake3.to_hex()[..16];
    let pid = std::process::id();
    // Step 1: Exclusively stage temporary file without deleting colliding/racing entries.
    let mut staged_pick: Option<(PathBuf, usize)> = None;
    for _ in 0..64 {
        let cand = dir.join(format!(
            ".{final_name}.staging.{suffix}.{pid}.{}.tmp",
            STAGE_NONCE.fetch_add(1, Ordering::Relaxed)
        ));
        if fs.path_present(&cand) {
            continue;
        }
        match fs.write_temp_exclusive(&cand, bytes)? {
            Some(n) => {
                staged_pick = Some((cand, n));
                break;
            }
            None => continue,
        }
    }
    let Some((temp_path, written)) = staged_pick else {
        return Err(PersistFault::VerificationFailed {
            detail: format!("staging path collision for `{final_name}` after 64 nonces"),
        });
    };
    if written != bytes.len() {
        let _ = fs.remove_file(&temp_path);
        return Err(PersistFault::ShortWrite {
            expected: bytes.len(),
            written,
        });
    }

    // Step 2: Re-read and verify staged bytes before flush & rename.
    let staged = match fs.read_bytes_bounded(&temp_path, bytes.len()) {
        Ok(b) => b,
        Err(err) => {
            let _ = fs.remove_file(&temp_path);
            return Err(err);
        }
    };
    if staged.len() != bytes.len() {
        let _ = fs.remove_file(&temp_path);
        return Err(PersistFault::ShortWrite {
            expected: bytes.len(),
            written: staged.len(),
        });
    }
    if staged != bytes {
        let _ = fs.remove_file(&temp_path);
        return Err(PersistFault::VerificationFailed {
            detail: format!("staged bytes for `{final_name}` differ from source bytes"),
        });
    }
    if let Err(err) = check.verify(&staged) {
        let _ = fs.remove_file(&temp_path);
        return Err(err);
    }

    // Step 3: Flush staged file (F_FULLFSYNC on Darwin, fsync on Linux).
    if let Err(err) = fs.flush_file(&temp_path, flush_mode) {
        let _ = fs.remove_file(&temp_path);
        return Err(err);
    }

    // Step 4: Atomic publish into final path (never overwriting existing file/symlink when preserve_existing is set).
    if preserve_existing {
        match fs.link_exclusive(&temp_path, &final_path) {
            Ok(true) => {}
            Ok(false) => {
                fs.remove_file(&temp_path)?;
                return preserve(fs);
            }
            Err(PersistFault::UnlinkFailed { detail }) => {
                // `hard_link` already made `final_path` visible in `dir`; flush `dir` before
                // surfacing the staging unlink error so a crash cannot drop `final_path`.
                if let Err(flush_err) = fs.flush_dir(dir, flush_mode) {
                    return Err(PersistFault::UnlinkFailed {
                        detail: format!("{detail}; additionally dir flush failed: {flush_err}"),
                    });
                }
                return Err(PersistFault::UnlinkFailed { detail });
            }
            Err(err) => {
                let _ = fs.remove_file(&temp_path);
                return Err(err);
            }
        }
    } else if let Err(err) = fs.rename(&temp_path, &final_path) {
        let _ = fs.remove_file(&temp_path);
        return Err(err);
    }

    // Step 5: Flush containing directory.
    fs.flush_dir(dir, flush_mode)?;

    Ok(DurableName {
        path: final_path,
        bytes_written: bytes.len(),
        blake3: expected_blake3,
        class,
        flush_mode,
        preserved_existing: false,
    })
}

#[cfg(unix)]
pub const fn unix_nofollow_nonblock_flags() -> i32 {
    #[cfg(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "tvos",
        target_os = "watchos",
        target_os = "visionos",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd",
        target_os = "dragonfly"
    ))]
    {
        0x0100 | 0x0004 // O_NOFOLLOW | O_NONBLOCK (BSD/Apple)
    }
    #[cfg(all(
        any(target_os = "linux", target_os = "android"),
        any(
            target_arch = "x86_64",
            target_arch = "x86",
            target_arch = "riscv64",
            target_arch = "riscv32",
            target_arch = "loongarch64",
            target_arch = "s390x"
        )
    ))]
    {
        0o400000 | 0o4000 // O_NOFOLLOW | O_NONBLOCK
    }
    #[cfg(all(
        any(target_os = "linux", target_os = "android"),
        any(
            target_arch = "aarch64",
            target_arch = "arm",
            target_arch = "powerpc",
            target_arch = "powerpc64",
            target_arch = "m68k"
        )
    ))]
    {
        0o100000 | 0o4000 // O_NOFOLLOW | O_NONBLOCK
    }
    #[cfg(all(
        any(target_os = "linux", target_os = "android"),
        any(target_arch = "mips", target_arch = "mips64")
    ))]
    {
        0o400000 | 0o200 // O_NOFOLLOW | O_NONBLOCK
    }
    #[cfg(all(
        any(target_os = "linux", target_os = "android"),
        any(target_arch = "sparc", target_arch = "sparc64")
    ))]
    {
        0o400000 | 0x4000 // O_NOFOLLOW | O_NONBLOCK
    }
    #[cfg(any(target_os = "illumos", target_os = "solaris"))]
    {
        0x20000 | 0x80 // O_NOFOLLOW | O_NONBLOCK
    }
    #[cfg(not(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "tvos",
        target_os = "watchos",
        target_os = "visionos",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd",
        target_os = "dragonfly",
        target_os = "illumos",
        target_os = "solaris",
        all(
            any(target_os = "linux", target_os = "android"),
            any(
                target_arch = "x86_64",
                target_arch = "x86",
                target_arch = "riscv64",
                target_arch = "riscv32",
                target_arch = "loongarch64",
                target_arch = "s390x",
                target_arch = "aarch64",
                target_arch = "arm",
                target_arch = "powerpc",
                target_arch = "powerpc64",
                target_arch = "m68k",
                target_arch = "mips",
                target_arch = "mips64",
                target_arch = "sparc",
                target_arch = "sparc64"
            )
        )
    )))]
    {
        compile_error!("unsupported Unix target: add verified O_NOFOLLOW | O_NONBLOCK constants")
    }
}

/// Durable unlink: removes a file and flushes its parent directory (§39.4, BD-024).
pub fn unlink_durable(dir: &Path, file_name: &str) -> Result<(), PersistFault> {
    let mut fs = OsDurableFs::new();
    unlink_durable_with_fs(&mut fs, dir, file_name)
}

pub fn unlink_durable_with_fs<F: DurableFs>(
    fs: &mut F,
    dir: &Path,
    file_name: &str,
) -> Result<(), PersistFault> {
    validate_final_name(file_name)?;
    fs.check_dir(dir)?;
    let path = dir.join(file_name);
    let mode = fs.flush_mode();
    fs.remove_file(&path)?;
    fs.flush_dir(dir, mode)
}
