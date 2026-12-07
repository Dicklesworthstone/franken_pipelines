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
    fn flush_file(&mut self, temp_path: &Path, mode: FlushMode) -> Result<(), PersistFault>;
    fn rename(&mut self, from: &Path, to: &Path) -> Result<(), PersistFault>;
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

impl OsDurableFs {
    pub fn new() -> Self {
        Self::default()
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
        path.exists()
    }

    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>, PersistFault> {
        fs::read(path).map_err(|e| PersistFault::VerificationFailed {
            detail: format!("failed reading staged file `{}`: {e}", path.display()),
        })
    }

    fn read_bytes_bounded(&self, path: &Path, max_bytes: usize) -> Result<Vec<u8>, PersistFault> {
        let fault = |error: io::Error| PersistFault::VerificationFailed {
            detail: format!("bounded read of `{}` failed: {error}", path.display()),
        };
        let max_len = u64::try_from(max_bytes).ok()
            .and_then(|length| length.checked_add(1))
            .ok_or_else(|| PersistFault::VerificationFailed {
                detail: "bounded read limit does not fit file length".into(),
            })?;
        let file = File::open(path).map_err(fault)?;
        if file.metadata().map_err(fault)?.len() >= max_len {
            return Err(PersistFault::VerificationFailed {
                detail: format!("file `{}` exceeds {max_bytes}-byte read limit", path.display()),
            });
        }
        // The extra byte detects a file growing after metadata inspection.
        // `take` prevents that growth from causing an unbounded allocation.
        let mut bytes = Vec::new();
        file.take(max_len).read_to_end(&mut bytes).map_err(fault)?;
        if bytes.len() > max_bytes {
            return Err(PersistFault::VerificationFailed {
                detail: format!("file `{}` exceeds {max_bytes}-byte read limit", path.display()),
            });
        }
        Ok(bytes)
    }

    fn write_temp(&mut self, temp_path: &Path, bytes: &[u8]) -> Result<usize, PersistFault> {
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .read(true)
            .open(temp_path)
            .map_err(|e| Self::classify_io(e, true))?;
        file.write_all(bytes)
            .map_err(|e| Self::classify_io(e, true))?;
        self.staged_files.insert(temp_path.to_path_buf(), file);
        Ok(bytes.len())
    }

    fn flush_file(&mut self, temp_path: &Path, _mode: FlushMode) -> Result<(), PersistFault> {
        let file = match self.staged_files.remove(temp_path) {
            Some(f) => f,
            None => OpenOptions::new()
                .read(true)
                .write(true)
                .open(temp_path)
                .map_err(|e| PersistFault::FileFlushFailed {
                    detail: e.to_string(),
                })?,
        };
        file.sync_all().map_err(|e| PersistFault::FileFlushFailed {
            detail: e.to_string(),
        })
    }

    fn rename(&mut self, from: &Path, to: &Path) -> Result<(), PersistFault> {
        fs::rename(from, to).map_err(|e| PersistFault::RenameFailed {
            detail: e.to_string(),
        })
    }

    fn flush_dir(&mut self, dir: &Path, _mode: FlushMode) -> Result<(), PersistFault> {
        let handle = File::open(dir).map_err(|e| PersistFault::DirFlushFailed {
            detail: e.to_string(),
        })?;
        handle.sync_all().map_err(|e| PersistFault::DirFlushFailed {
            detail: e.to_string(),
        })
    }

    fn remove_file(&mut self, path: &Path) -> Result<(), PersistFault> {
        self.staged_files.remove(path);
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
    let final_path = dir.join(final_name);
    let expected_blake3 = hash::hash(bytes);
    let flush_mode = fs.flush_mode();

    if preserve_existing && fs.exists(&final_path) {
        let existing = fs.read_bytes_bounded(&final_path, bytes.len())?;
        check.verify(&existing)?;
        if hash::hash(&existing) != expected_blake3 {
            return Err(PersistFault::VerificationFailed {
                detail: format!(
                    "existing durable file `{}` disagrees with candidate digest",
                    final_path.display()
                ),
            });
        }
        // A matching name can survive a failed publication (in particular, a
        // rename followed by a failed directory flush). Byte equality alone is
        // not a persistence receipt. Establish this attempt's file/name ordering
        // without replacing the existing inode or changing the earlier outcome.
        fs.flush_file(&final_path, flush_mode)?;
        fs.flush_dir(dir, flush_mode)?;
        return Ok(DurableName {
            path: final_path,
            bytes_written: existing.len(),
            blake3: expected_blake3,
            class,
            flush_mode,
            preserved_existing: true,
        });
    }

    let suffix = &expected_blake3.to_hex()[..16];
    let nonce = STAGE_NONCE.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let temp_path = dir.join(format!(".{final_name}.staging.{suffix}.{pid}.{nonce}.tmp"));
    if fs.exists(&temp_path) {
        let _ = fs.remove_file(&temp_path);
    }

    // Step 1: Write temporary staged file.
    let written = match fs.write_temp(&temp_path, bytes) {
        Ok(n) => n,
        Err(err) => {
            if fs.exists(&temp_path) {
                let _ = fs.remove_file(&temp_path);
            }
            return Err(err);
        }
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

    // Step 4: Atomic rename into final path.
    if let Err(err) = fs.rename(&temp_path, &final_path) {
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
    let path = dir.join(file_name);
    let mode = fs.flush_mode();
    fs.remove_file(&path)?;
    fs.flush_dir(dir, mode)
}
