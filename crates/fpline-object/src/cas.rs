//! FMT-CAS-1 durable root-last CAS store, OB-SEAL journal, RawObject provenance, and
//! anchor-preserving reachability GC (BD-024).

#[path = "writer.rs"]
mod writer;
pub use writer::StreamWriteOptions;

use crate::merkle::{
    CHUNK_SIZE, ChunkRef, MerkleLayout, build_merkle_layout_with_chunk_size, bytes_to_hex,
    chunk_content_digest, compute_root_from_chunks,
};
use crate::reader::{ReaderFs, VerifiedObjectReader};
use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{self, Digest};
use fpline_formats::CodecError;
use fpline_formats::frame::{self, VersionPolicy};
use fpline_runtime::storage::{
    DurabilityClass, DurableFs, IntegrityCheck, OsDurableFs, PersistFault, publish_durable_with_fs,
    unlink_durable_with_fs,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

/// FPLN frame kind for FMT-CAS-1 root manifests.
pub const FMT_CAS_ROOT_KIND: u16 = 0xCA51;
/// FPLN frame kind for OB-SEAL journal records.
pub const FMT_CAS_JOURNAL_KIND: u16 = 0xCA52;
/// Maximum root manifest body size (16 MiB).
pub const MAX_MANIFEST_BYTES: usize = 16 * 1024 * 1024;
const MAX_MANIFEST_FRAME_BYTES: usize =
    MAX_MANIFEST_BYTES + frame::HEADER_LEN + frame::CHECKSUM_LEN;
/// Format version policy (N = 1).
pub const CAS_VERSION_POLICY: VersionPolicy = VersionPolicy::initial();

/// Provenance attached to a `RawObject` (§47.6).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawProvenance {
    pub source_key: String,
    pub parser_id: String,
    pub parser_version: String,
    pub locator: String,
    pub retrieved_at_utc: String,
}

impl ClassifiedOutput for RawProvenance {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Published FMT-CAS-1 root manifest linking a Merkle root to its ordered chunk list
/// and optional `RawObject` SHA-256 + provenance.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CasManifest {
    pub root: Digest,
    pub total_bytes: u64,
    pub levels: u8,
    pub raw_sha256: [u8; 32],
    pub chunks: Vec<ChunkRef>,
    pub provenance: Option<RawProvenance>,
}

impl CasManifest {
    pub fn raw_sha256_hex(&self) -> String {
        bytes_to_hex(&self.raw_sha256)
    }

    pub fn encode_body(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(self.root.as_bytes());
        out.extend_from_slice(&self.total_bytes.to_le_bytes());
        out.push(self.levels);
        out.extend_from_slice(&self.raw_sha256);
        out.extend_from_slice(&(self.chunks.len() as u32).to_le_bytes());
        for c in &self.chunks {
            out.extend_from_slice(&c.index.to_le_bytes());
            out.extend_from_slice(&c.byte_len.to_le_bytes());
            out.extend_from_slice(c.digest.as_bytes());
        }
        match &self.provenance {
            None => out.push(0),
            Some(p) => {
                out.push(1);
                write_str(&mut out, &p.source_key);
                write_str(&mut out, &p.parser_id);
                write_str(&mut out, &p.parser_version);
                write_str(&mut out, &p.locator);
                write_str(&mut out, &p.retrieved_at_utc);
            }
        }
        out
    }

    pub fn encode_frame(&self) -> Result<Vec<u8>, CasError> {
        let body = self.encode_body();
        frame::encode(
            FMT_CAS_ROOT_KIND,
            CAS_VERSION_POLICY.current(),
            &body,
            MAX_MANIFEST_BYTES,
        )
        .map_err(CasError::Codec)
    }

    pub fn decode_frame(bytes: &[u8]) -> Result<Self, CasError> {
        let f = frame::decode(bytes, FMT_CAS_ROOT_KIND, CAS_VERSION_POLICY, MAX_MANIFEST_BYTES)
            .map_err(CasError::Codec)?;
        Self::decode_body(f.body)
    }

    /// Check the chunks, length and raw SHA-256 of this decoded manifest.
    /// Recovery has already authenticated the frame and checked the directory
    /// chain. It must not reopen a different manifest or require a live journal.
    pub fn verify_payload_in(&self, chunks_dir: &Path) -> Result<(), CasError> {
        CasStore::visit_verified_chunks(chunks_dir, &OsDurableFs::new(), self, |_| Ok(()))
    }

    pub fn decode_body(body: &[u8]) -> Result<Self, CasError> {
        let mut cursor = 0usize;
        let root = Digest::from_bytes(read_array::<32>(body, &mut cursor)?);
        let total_bytes = u64::from_le_bytes(read_array::<8>(body, &mut cursor)?);
        let levels = read_u8(body, &mut cursor)?;
        let raw_sha256 = read_array::<32>(body, &mut cursor)?;
        let count = u32::from_le_bytes(read_array::<4>(body, &mut cursor)?) as usize;
        if count == 0 {
            return Err(CasError::Codec(CodecError::InvalidField("chunks")));
        }
        let remaining = body.len().saturating_sub(cursor);
        let needed_chunk_bytes = count.saturating_mul(40);
        if needed_chunk_bytes > remaining {
            return Err(CasError::Codec(CodecError::Truncated {
                needed: cursor.saturating_add(needed_chunk_bytes),
                available: body.len(),
            }));
        }
        let mut chunks = Vec::with_capacity(count);
        for expected_idx in 0..count {
            let index = u32::from_le_bytes(read_array::<4>(body, &mut cursor)?);
            if index as usize != expected_idx {
                return Err(CasError::Codec(CodecError::NonCanonical("chunk index")));
            }
            let byte_len = u32::from_le_bytes(read_array::<4>(body, &mut cursor)?);
            if byte_len as usize > CHUNK_SIZE {
                return Err(CasError::Codec(CodecError::InvalidField("chunk.byte_len")));
            }
            let digest = Digest::from_bytes(read_array::<32>(body, &mut cursor)?);
            chunks.push(ChunkRef {
                index,
                digest,
                byte_len,
            });
        }
        let has_prov = read_u8(body, &mut cursor)?;
        let provenance = match has_prov {
            0 => None,
            1 => Some(RawProvenance {
                source_key: read_str(body, &mut cursor)?,
                parser_id: read_str(body, &mut cursor)?,
                parser_version: read_str(body, &mut cursor)?,
                locator: read_str(body, &mut cursor)?,
                retrieved_at_utc: read_str(body, &mut cursor)?,
            }),
            _ => return Err(CasError::Codec(CodecError::InvalidField("provenance flag"))),
        };
        if cursor != body.len() {
            return Err(CasError::Codec(CodecError::TrailingBytes));
        }

        // Verify Merkle root matches chunk list.
        let (computed_root, computed_levels) = compute_root_from_chunks(&chunks);
        if computed_root != root || computed_levels != levels {
            return Err(CasError::MerkleRootMismatch {
                expected: root,
                observed: computed_root,
            });
        }
        let sum_len: u64 = chunks.iter().map(|c| u64::from(c.byte_len)).sum();
        if sum_len != total_bytes {
            return Err(CasError::Codec(CodecError::InvalidField("total_bytes")));
        }

        Ok(Self {
            root,
            total_bytes,
            levels,
            raw_sha256,
            chunks,
            provenance,
        })
    }
}

impl ClassifiedOutput for CasManifest {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// OB-SEAL obligation lifecycle state (§39.4, §39.7).
/// Conservation invariant: `reserved == committed + aborted + live`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ObSealStatus {
    Live,
    Committed,
    Aborted,
}

impl ObSealStatus {
    pub const fn as_u8(self) -> u8 {
        match self {
            Self::Live => 1,
            Self::Committed => 2,
            Self::Aborted => 3,
        }
    }

    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::Live),
            2 => Some(Self::Committed),
            3 => Some(Self::Aborted),
            _ => None,
        }
    }
}

impl ClassifiedOutput for ObSealStatus {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Journal entry for one `OB-SEAL` staged set.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObSealRecord {
    pub obligation_id: String,
    pub root: Digest,
    pub chunks: Vec<Digest>,
    pub status: ObSealStatus,
}

impl ObSealRecord {
    pub fn encode_frame(&self) -> Result<Vec<u8>, CasError> {
        let mut body = Vec::new();
        write_str(&mut body, &self.obligation_id);
        body.extend_from_slice(self.root.as_bytes());
        body.push(self.status.as_u8());
        body.extend_from_slice(&(self.chunks.len() as u32).to_le_bytes());
        for c in &self.chunks {
            body.extend_from_slice(c.as_bytes());
        }
        frame::encode(
            FMT_CAS_JOURNAL_KIND,
            CAS_VERSION_POLICY.current(),
            &body,
            MAX_MANIFEST_BYTES,
        )
        .map_err(CasError::Codec)
    }

    pub fn decode_frame(bytes: &[u8]) -> Result<Self, CasError> {
        let f = frame::decode(
            bytes,
            FMT_CAS_JOURNAL_KIND,
            CAS_VERSION_POLICY,
            MAX_MANIFEST_BYTES,
        )
        .map_err(CasError::Codec)?;
        let mut cursor = 0usize;
        let obligation_id = read_str(f.body, &mut cursor)?;
        let root = Digest::from_bytes(read_array::<32>(f.body, &mut cursor)?);
        let status = ObSealStatus::from_u8(read_u8(f.body, &mut cursor)?)
            .ok_or(CasError::Codec(CodecError::InvalidField("ob_seal_status")))?;
        let count = u32::from_le_bytes(read_array::<4>(f.body, &mut cursor)?) as usize;
        let remaining = f.body.len().saturating_sub(cursor);
        let needed_bytes = count.saturating_mul(32);
        if needed_bytes > remaining {
            return Err(CasError::Codec(CodecError::Truncated {
                needed: cursor.saturating_add(needed_bytes),
                available: f.body.len(),
            }));
        }
        let mut chunks = Vec::with_capacity(count);
        for _ in 0..count {
            chunks.push(Digest::from_bytes(read_array::<32>(f.body, &mut cursor)?));
        }
        if cursor != f.body.len() {
            return Err(CasError::Codec(CodecError::TrailingBytes));
        }
        Ok(Self {
            obligation_id,
            root,
            chunks,
            status,
        })
    }
}

impl ClassifiedOutput for ObSealRecord {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// OB-SEAL accounting summary verifying `reserved == committed + aborted + live`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObSealConservation {
    pub reserved: usize,
    pub committed: usize,
    pub aborted: usize,
    pub live: usize,
}

impl ObSealConservation {
    pub const fn holds(self) -> bool {
        self.reserved == self.committed + self.aborted + self.live
    }
}

impl ClassifiedOutput for ObSealConservation {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Receipt returned when storing a `RawObject`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawObjectReceipt {
    pub root: Digest,
    pub raw_sha256: [u8; 32],
    pub total_bytes: u64,
    pub chunk_count: usize,
    pub obligation_id: String,
    pub provenance: RawProvenance,
}

impl RawObjectReceipt {
    pub fn raw_sha256_hex(&self) -> String {
        bytes_to_hex(&self.raw_sha256)
    }
}

impl ClassifiedOutput for RawObjectReceipt {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Anchor root reference supplied to reachability GC (covers both old and current anchors).
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct AnchorRetention {
    pub anchor_id: String,
    pub roots: BTreeSet<Digest>,
}

/// GC disposition summary with deterministic reachability digest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GcReport {
    pub retained_roots: BTreeSet<Digest>,
    pub retained_chunks: BTreeSet<Digest>,
    pub collected_roots: BTreeSet<Digest>,
    pub collected_chunks: BTreeSet<Digest>,
    pub reachability_digest: Digest,
}

impl ClassifiedOutput for GcReport {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CasError {
    Persist(PersistFault),
    Codec(CodecError),
    MissingChunk { root: Digest, chunk: Digest },
    MissingRoot { root: Digest },
    MerkleRootMismatch { expected: Digest, observed: Digest },
    ChunkDigestMismatch { expected: Digest, observed: Digest },
    RawSha256Mismatch { expected_hex: String, observed_hex: String },
    StreamLimitExceeded { maximum: u64, observed_at_least: u64 },
    StreamLengthMismatch { expected: u64, observed: u64 },
    ObligationAlreadyResolved { obligation_id: String, status: ObSealStatus },
    ObligationNotFound { obligation_id: String },
    AnchorProtected { root: Digest, anchor_id: String },
    SealProtected { root: Digest, obligation_id: String },
    Io { detail: String },
}

impl fmt::Display for CasError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Persist(e) => write!(f, "CAS persistence fault: {e}"),
            Self::Codec(e) => write!(f, "CAS codec error: {e}"),
            Self::MissingChunk { root, chunk } => {
                write!(f, "CAS root {root} references missing chunk {chunk}")
            }
            Self::MissingRoot { root } => write!(f, "CAS root {root} is not published"),
            Self::MerkleRootMismatch { expected, observed } => {
                write!(f, "CAS Merkle root mismatch: expected {expected}, observed {observed}")
            }
            Self::ChunkDigestMismatch { expected, observed } => {
                write!(f, "CAS chunk digest mismatch: expected {expected}, observed {observed}")
            }
            Self::RawSha256Mismatch {
                expected_hex,
                observed_hex,
            } => write!(
                f,
                "RawObject SHA-256 mismatch: expected {expected_hex}, observed {observed_hex}"
            ),
            Self::StreamLimitExceeded { maximum, observed_at_least } => write!(
                f, "CAS stream exceeds {maximum}-byte limit: observed at least {observed_at_least} bytes"
            ),
            Self::StreamLengthMismatch { expected, observed } => write!(
                f, "CAS stream expected {expected} bytes; read {observed} bytes before refusal"
            ),
            Self::ObligationAlreadyResolved {
                obligation_id,
                status,
            } => write!(
                f,
                "OB-SEAL obligation `{obligation_id}` already resolved as {status:?}"
            ),
            Self::ObligationNotFound { obligation_id } => {
                write!(f, "OB-SEAL obligation `{obligation_id}` not found")
            }
            Self::AnchorProtected { root, anchor_id } => {
                write!(f, "cannot collect CAS root {root}: protected by anchor `{anchor_id}`")
            }
            Self::SealProtected { root, obligation_id } => {
                write!(f, "cannot collect CAS root {root}: protected by live OB-SEAL `{obligation_id}`")
            }
            Self::Io { detail } => write!(f, "CAS I/O error: {detail}"),
        }
    }
}

impl std::error::Error for CasError {}

impl From<PersistFault> for CasError {
    fn from(value: PersistFault) -> Self {
        Self::Persist(value)
    }
}

/// Durable FMT-CAS-1 Content-Addressed Store.
pub struct CasStore {
    root_dir: PathBuf,
    chunks_dir: PathBuf,
    roots_dir: PathBuf,
    journal_dir: PathBuf,
    #[cfg(unix)]
    pinned_dirs: [(u64, u64); 4],
    chunk_size: usize,
    obligations: BTreeMap<String, ObSealRecord>,
    published_roots: BTreeSet<Digest>,
    published_chunks: BTreeSet<Digest>,
    next_obligation_seq: u64,
}

impl CasStore {
    /// Open or initialize a CAS store on disk with standard 4 MiB chunks.
    pub fn open(root_dir: impl AsRef<Path>) -> Result<Self, CasError> {
        Self::open_with_chunk_size(root_dir, CHUNK_SIZE)
    }

    /// Open or initialize a CAS store with an explicit chunk size (e.g. smaller for tests).
    pub fn open_with_chunk_size(
        root_dir: impl AsRef<Path>,
        chunk_size: usize,
    ) -> Result<Self, CasError> {
        Self::open_inner(root_dir, chunk_size, true)
    }

    /// Inspect an existing store without initializing missing directories or
    /// handing out a writable store to a recovery verifier.
    pub fn inspect_existing<T>(
        root_dir: impl AsRef<Path>,
        inspect: impl FnOnce(&Self) -> T,
    ) -> Result<T, CasError> {
        let store = Self::open_inner(root_dir, CHUNK_SIZE, false)?;
        Ok(inspect(&store))
    }

    fn open_inner(
        root_dir: impl AsRef<Path>,
        chunk_size: usize,
        create: bool,
    ) -> Result<Self, CasError> {
        if chunk_size == 0 || chunk_size > CHUNK_SIZE {
            return Err(CasError::Io {
                detail: "CAS chunk_size must be between 1 byte and 4 MiB".into(),
            });
        }
        // Strip trailing `/` and `/.` and reject empty/`..` paths so POSIX `lstat` cannot traverse
        // through a symlinked root directory (e.g. `sym/` or `sym/sub/..`).
        let raw_root = root_dir.as_ref();
        if raw_root.as_os_str().is_empty()
            || raw_root
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err(CasError::Io {
                detail: format!(
                    "refusing empty or parent-traversal CAS root `{}`",
                    raw_root.display()
                ),
            });
        }
        let root_dir: PathBuf = raw_root.components().collect();
        let chunks_dir = root_dir.join("chunks");
        let roots_dir = root_dir.join("roots");
        let journal_dir = root_dir.join("journal");
        let verify_real_dir = |dir: &Path| -> Result<fs::Metadata, CasError> {
            let m = fs::symlink_metadata(dir).map_err(|e| CasError::Io {
                detail: format!("failed stating `{}`: {e}", dir.display()),
            })?;
            if m.file_type().is_symlink() || !m.file_type().is_dir() {
                return Err(CasError::Io {
                    detail: format!("refusing symlink or non-directory `{}`", dir.display()),
                });
            }
            Ok(m)
        };
        #[cfg(unix)]
        let mut pinned_dirs = [(0u64, 0u64); 4];
        for (idx, dir) in [&root_dir, &chunks_dir, &roots_dir, &journal_dir].into_iter().enumerate() {
            let meta = match fs::symlink_metadata(dir) {
                Ok(m) if !m.file_type().is_symlink() && m.file_type().is_dir() => m,
                Ok(_) => {
                    return Err(CasError::Io {
                        detail: format!("refusing symlink or non-directory `{}`", dir.display()),
                    });
                }
                Err(e) if create && e.kind() == std::io::ErrorKind::NotFound => {
                    let cres = if idx == 0 { fs::create_dir_all(dir) } else { fs::create_dir(dir) };
                    match cres {
                        Ok(()) => {}
                        Err(ce) if ce.kind() == std::io::ErrorKind::AlreadyExists => {}
                        Err(ce) => {
                            return Err(CasError::Io {
                                detail: format!("failed creating `{}`: {ce}", dir.display()),
                            });
                        }
                    }
                    verify_real_dir(dir)?
                }
                Err(e) => {
                    return Err(CasError::Io {
                        detail: format!("failed stating `{}`: {e}", dir.display()),
                    });
                }
            };
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                pinned_dirs[idx] = (meta.dev(), meta.ino());
            }
            #[cfg(not(unix))]
            let _ = meta;
        }

        let mut store = Self {
            root_dir,
            chunks_dir,
            roots_dir,
            journal_dir,
            #[cfg(unix)]
            pinned_dirs,
            chunk_size,
            obligations: BTreeMap::new(),
            published_roots: BTreeSet::new(),
            published_chunks: BTreeSet::new(),
            next_obligation_seq: 1,
        };
        store.reload_from_disk()?;
        Ok(store)
    }

    fn verify_pinned_dirs(&self) -> Result<(), CasError> {
        let dirs = [&self.root_dir, &self.chunks_dir, &self.roots_dir, &self.journal_dir];
        for (idx, dir) in dirs.into_iter().enumerate() {
            let m = fs::symlink_metadata(dir).map_err(|e| CasError::Io {
                detail: format!("failed stating `{}`: {e}", dir.display()),
            })?;
            if m.file_type().is_symlink() || !m.file_type().is_dir() {
                return Err(CasError::Io {
                    detail: format!("refusing symlink or non-directory `{}`", dir.display()),
                });
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                if (m.dev(), m.ino()) != self.pinned_dirs[idx] {
                    return Err(CasError::Io {
                        detail: format!(
                            "CAS directory identity changed since open `{}`",
                            dir.display()
                        ),
                    });
                }
            }
            #[cfg(not(unix))]
            let _ = idx;
        }
        Ok(())
    }

    /// Serialize journal transitions and collection across independently opened
    /// stores. The directory itself is pinned, so there is no lock file to
    /// recreate or accidentally replace. Never hold this across a stream read.
    fn lock_mutation(&self) -> Result<fs::File, CasError> {
        self.verify_pinned_dirs()?;
        let journal = fs::File::open(&self.journal_dir).map_err(|e| CasError::Io {
            detail: format!("cannot open CAS journal directory for locking: {e}"),
        })?;
        journal.try_lock().map_err(|e| CasError::Io {
            detail: format!("cannot lock CAS journal for mutation: {e}"),
        })?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let meta = journal.metadata().map_err(|e| CasError::Io {
                detail: format!("cannot verify locked CAS journal: {e}"),
            })?;
            if (meta.dev(), meta.ino()) != self.pinned_dirs[3] {
                return Err(CasError::Io { detail: "CAS journal changed while locking".into() });
            }
        }
        self.verify_pinned_dirs()?;
        Ok(journal)
    }

    /// Scan durable chunks, published roots, and OB-SEAL journal records from disk.
    /// Any incomplete staged temporary files (`.staging.*.tmp`) remain invisible.
    pub fn reload_from_disk(&mut self) -> Result<(), CasError> {
        self.verify_pinned_dirs()?;
        let mut published_chunks = BTreeSet::new();
        let mut published_roots = BTreeSet::new();
        let mut obligations = BTreeMap::new();
        let reader = OsDurableFs::new();

        for entry in read_dir_sorted(&self.chunks_dir)? {
            let name = entry
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| {
                    CasError::Persist(PersistFault::VerificationFailed {
                        detail: format!("non-UTF-8 chunk entry `{}`", entry.display()),
                    })
                })?
                .to_owned();
            if name.starts_with('.') {
                continue;
            }
            if let Some(hex) = name.strip_suffix(".chunk") {
                let sm = fs::symlink_metadata(&entry).map_err(|e| {
                    CasError::Persist(PersistFault::VerificationFailed {
                        detail: format!("failed stating chunk `{}`: {e}", entry.display()),
                    })
                })?;
                if !sm.file_type().is_file() {
                    return Err(CasError::Persist(PersistFault::VerificationFailed {
                        detail: format!("refusing symlink or non-regular file `{}`", entry.display()),
                    }));
                }
                let digest = Digest::parse_hex(hex).map_err(|_| {
                    CasError::Persist(PersistFault::VerificationFailed {
                        detail: format!("non-canonical chunk filename `{name}`"),
                    })
                })?;
                published_chunks.insert(digest);
            }
        }

        for entry in read_dir_sorted(&self.roots_dir)? {
            let name = entry
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| {
                    CasError::Persist(PersistFault::VerificationFailed {
                        detail: format!("non-UTF-8 root entry `{}`", entry.display()),
                    })
                })?
                .to_owned();
            if name.starts_with('.') {
                continue;
            }
            if let Some(hex) = name.strip_suffix(".root") {
                let digest = Digest::parse_hex(hex).map_err(|_| {
                    CasError::Persist(PersistFault::VerificationFailed {
                        detail: format!("non-canonical root filename `{name}`"),
                    })
                })?;
                let raw = reader.read_bytes_bounded(&entry, MAX_MANIFEST_FRAME_BYTES)?;
                let manifest = CasManifest::decode_frame(&raw)?;
                if manifest.root != digest {
                    return Err(CasError::MerkleRootMismatch {
                        expected: digest,
                        observed: manifest.root,
                    });
                }
                published_roots.insert(digest);
            }
        }

        let mut max_seq = 0u64;
        for entry in read_dir_sorted(&self.journal_dir)? {
            let name = entry
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| {
                    CasError::Persist(PersistFault::VerificationFailed {
                        detail: format!("non-UTF-8 journal entry `{}`", entry.display()),
                    })
                })?
                .to_owned();
            if name.starts_with('.') || !name.ends_with(".obseal") {
                continue;
            }
            let raw = reader.read_bytes_bounded(&entry, MAX_MANIFEST_FRAME_BYTES)?;
            let rec = ObSealRecord::decode_frame(&raw)?;
            if name != format!("{}.obseal", rec.obligation_id) {
                return Err(CasError::Persist(PersistFault::VerificationFailed {
                    detail: format!(
                        "journal filename `{name}` does not match obligation_id `{}`",
                        rec.obligation_id
                    ),
                }));
            }
            if let Some(suffix) = rec.obligation_id.strip_prefix("obseal_")
                && !suffix.is_empty()
                && suffix.bytes().all(|b| b.is_ascii_digit())
            {
                let num = suffix.parse::<u64>().map_err(|_| {
                    CasError::Persist(PersistFault::VerificationFailed {
                        detail: format!("obseal sequence counter overflowed u64::MAX in `{name}`"),
                    })
                })?;
                max_seq = max_seq.max(num);
            }
            obligations.insert(rec.obligation_id.clone(), rec);
        }
        let next_obligation_seq = max_seq.checked_add(1).ok_or_else(|| {
            CasError::Persist(PersistFault::VerificationFailed {
                detail: "obseal sequence counter overflowed u64::MAX".to_owned(),
            })
        })?;
        // A failed scan must leave the entire previous cut intact, especially
        // the live reservations that protect staged chunks from collection.
        self.verify_pinned_dirs()?;
        self.published_chunks = published_chunks;
        self.published_roots = published_roots;
        self.obligations = obligations;
        self.next_obligation_seq = next_obligation_seq;
        Ok(())
    }

    pub fn root_dir(&self) -> &Path {
        &self.root_dir
    }

    pub fn chunk_path(&self, digest: Digest) -> PathBuf {
        Self::chunk_path_in(&self.chunks_dir, digest)
    }

    fn chunk_path_in(dir: &Path, digest: Digest) -> PathBuf {
        dir.join(format!("{digest}.chunk"))
    }

    pub fn root_path(&self, root: Digest) -> PathBuf {
        self.roots_dir.join(format!("{}.root", root.to_hex()))
    }

    pub fn has_root(&self, root: Digest) -> bool {
        self.published_roots.contains(&root)
    }

    pub fn has_chunk(&self, chunk: Digest) -> bool {
        self.published_chunks.contains(&chunk)
    }

    pub fn published_roots(&self) -> &BTreeSet<Digest> {
        &self.published_roots
    }

    pub fn obligations(&self) -> &BTreeMap<String, ObSealRecord> {
        &self.obligations
    }

    pub fn ob_seal_conservation(&self) -> ObSealConservation {
        let mut committed = 0;
        let mut aborted = 0;
        let mut live = 0;
        for rec in self.obligations.values() {
            match rec.status {
                ObSealStatus::Live => live += 1,
                ObSealStatus::Committed => committed += 1,
                ObSealStatus::Aborted => aborted += 1,
            }
        }
        ObSealConservation {
            reserved: self.obligations.len(),
            committed,
            aborted,
            live,
        }
    }

    /// Store canonical bytes with root-last publication using the real OS filesystem.
    pub fn put_bytes(&mut self, bytes: &[u8]) -> Result<(CasManifest, String), CasError> {
        self.verify_pinned_dirs()?;
        let mut fs = OsDurableFs::new();
        self.put_bytes_with_fs(&mut fs, bytes, None)
    }

    /// Store a `RawObject` with provenance metadata and independent SHA-256 verification.
    pub fn put_raw_object(
        &mut self,
        bytes: &[u8],
        provenance: RawProvenance,
    ) -> Result<RawObjectReceipt, CasError> {
        self.verify_pinned_dirs()?;
        let mut fs = OsDurableFs::new();
        let (manifest, obligation_id) =
            self.put_bytes_with_fs(&mut fs, bytes, Some(provenance.clone()))?;
        Ok(RawObjectReceipt {
            root: manifest.root,
            raw_sha256: manifest.raw_sha256,
            total_bytes: manifest.total_bytes,
            chunk_count: manifest.chunks.len(),
            obligation_id,
            provenance,
        })
    }

    // Caller holds the journal lock. Another handle may have consumed a
    // sequence since open, including an indeterminate post-rename write.
    fn reserve_seal<F: DurableFs>(
        &mut self,
        fs: &mut F,
        root: Digest,
        chunks: Vec<Digest>,
    ) -> Result<String, CasError> {
        let obligation_id = loop {
            let seq = self.next_obligation_seq;
            self.next_obligation_seq = seq.checked_add(1).ok_or_else(|| {
                CasError::Persist(PersistFault::VerificationFailed {
                    detail: "obseal sequence counter overflowed u64::MAX".to_owned(),
                })
            })?;
            let id = format!("obseal_{seq:08}");
            if !fs.path_present(&self.journal_dir.join(format!("{id}.obseal"))) {
                break id;
            }
        };
        let live = ObSealRecord {
            obligation_id: obligation_id.clone(), root, chunks, status: ObSealStatus::Live,
        };
        self.write_obligation_with_fs(fs, &live)?;
        self.obligations.insert(obligation_id.clone(), live);
        Ok(obligation_id)
    }

    fn read_seal<F: DurableFs>(&self, fs: &F, id: &str) -> Result<ObSealRecord, CasError> {
        let path = self.journal_dir.join(format!("{id}.obseal"));
        ObSealRecord::decode_frame(&fs.read_bytes_bounded(&path, MAX_MANIFEST_FRAME_BYTES)?)
    }

    // Never use a stale in-memory Live state to overwrite a peer's decision.
    fn live_seal<F: DurableFs>(&self, fs: &F, id: &str) -> Result<ObSealRecord, CasError> {
        let expected = self.obligations.get(id).ok_or_else(|| CasError::ObligationNotFound {
            obligation_id: id.to_owned(),
        })?;
        let stored = self.read_seal(fs, id)?;
        if stored.status != ObSealStatus::Live {
            return Err(CasError::ObligationAlreadyResolved {
                obligation_id: id.to_owned(), status: stored.status,
            });
        }
        if &stored != expected {
            return Err(CasError::Persist(PersistFault::VerificationFailed {
                detail: format!("OB-SEAL {id} changed since reservation"),
            }));
        }
        Ok(stored)
    }

    /// Stage chunks under a live `OB-SEAL` obligation WITHOUT publishing the root yet.
    /// Useful for crash/abort/mixed-reference testing and explicit two-phase staging.
    pub fn stage_bytes_with_fs<F: DurableFs>(
        &mut self,
        fs: &mut F,
        bytes: &[u8],
        provenance: Option<RawProvenance>,
    ) -> Result<(CasManifest, String), CasError> {
        let layout: MerkleLayout = build_merkle_layout_with_chunk_size(bytes, self.chunk_size);
        let _guard = self.lock_mutation()?;
        let chunk_digests = layout.chunks.iter().map(|c| c.digest).collect();
        let obligation_id = self.reserve_seal(fs, layout.root, chunk_digests)?;

        // Stage and durably publish every chunk (preserving existing identical chunks).
        if bytes.is_empty() {
            let chunk = layout.chunks[0];
            let name = format!("{}.chunk", chunk.digest.to_hex());
            publish_durable_with_fs(
                fs,
                &self.chunks_dir,
                &name,
                &[],
                IntegrityCheck::Blake3(chunk.digest),
                DurabilityClass::Durable,
                true,
            )?;
            self.published_chunks.insert(chunk.digest);
        } else {
            for (chunk, slice) in layout.chunks.iter().zip(bytes.chunks(self.chunk_size)) {
                let name = format!("{}.chunk", chunk.digest.to_hex());
                publish_durable_with_fs(
                    fs,
                    &self.chunks_dir,
                    &name,
                    slice,
                    IntegrityCheck::Blake3(chunk.digest),
                    DurabilityClass::Durable,
                    true,
                )?;
                self.published_chunks.insert(chunk.digest);
            }
        }

        let manifest = CasManifest {
            root: layout.root,
            total_bytes: layout.total_bytes,
            levels: layout.levels,
            raw_sha256: layout.raw_sha256,
            chunks: layout.chunks,
            provenance,
        };
        Ok((manifest, obligation_id))
    }

    /// Publish a previously staged manifest (root-last) after rechecking every chunk's
    /// bytes, length, BLAKE3 and the complete raw SHA-256, then confirming durability.
    /// Verification retains one chunk and an incremental SHA-256 state, never a
    /// second object-sized payload buffer.
    /// Resolve its `OB-SEAL` obligation to `Committed` only after root publication.
    pub fn commit_root_with_fs<F: DurableFs>(
        &mut self,
        fs: &mut F,
        manifest: &CasManifest,
        obligation_id: &str,
    ) -> Result<(), CasError> {
        let _guard = self.lock_mutation()?;
        let existing = self.live_seal(fs, obligation_id)?;
        if existing.root != manifest.root {
            return Err(CasError::MerkleRootMismatch {
                expected: existing.root,
                observed: manifest.root,
            });
        }
        let manifest_chunk_digests: Vec<Digest> = manifest.chunks.iter().map(|c| c.digest).collect();
        if existing.chunks != manifest_chunk_digests {
            return Err(CasError::Codec(CodecError::InvalidField("manifest.chunks")));
        }
        let sum_len: u64 = manifest.chunks.iter().map(|c| u64::from(c.byte_len)).sum();
        if sum_len != manifest.total_bytes {
            return Err(CasError::Codec(CodecError::InvalidField("total_bytes")));
        }

        // Verify Merkle root matches manifest chunks and EVERY chunk is durably present.
        let (computed_root, computed_levels) = compute_root_from_chunks(&manifest.chunks);
        if computed_root != manifest.root || computed_levels != manifest.levels {
            return Err(CasError::MerkleRootMismatch {
                expected: manifest.root,
                observed: computed_root,
            });
        }
        let frame = manifest.encode_frame()?;
        // Apply the same canonical manifest checks used on retrieval before writing
        // any root. A successful publication must be readable by the live decoder.
        CasManifest::decode_frame(&frame)?;
        // Stage and commit may be separated by a restart or an external storage
        // fault. Existence alone proves neither byte integrity nor durability.
        Self::visit_verified_chunks(&self.chunks_dir, fs, manifest, |_| Ok(()))?;
        let mode = fs.flush_mode();
        let mut flushed = BTreeSet::new();
        for chunk in &manifest.chunks {
            let path = self.chunk_path(chunk.digest);
            if !fs.path_present(&path) {
                return Err(CasError::MissingChunk {
                    root: manifest.root,
                    chunk: chunk.digest,
                });
            }
            if !fs.exists(&path) {
                return Err(CasError::Persist(PersistFault::VerificationFailed {
                    detail: format!("refusing symlink or non-regular file `{}`", path.display()),
                }));
            }
            if flushed.insert(chunk.digest) {
                fs.flush_file(&path, mode)?;
            }
        }
        fs.flush_dir(&self.chunks_dir, mode)?;
        // Confirm chunks/roots/journal directory names and the CAS directory's
        // own name before the root can make those payloads authoritative.
        fs.flush_dir(&self.root_dir, mode)?;
        if let Some(parent) = self.root_dir.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs.flush_dir(parent, mode)?;
        }

        self.verify_pinned_dirs()?;
        let frame_digest = hash::hash(&frame);
        let root_name = format!("{}.root", manifest.root.to_hex());
        let root_path = self.roots_dir.join(&root_name);
        let verify_existing_content = |fs: &F| -> Result<(), CasError> {
            let existing_frame = fs.read_bytes_bounded(&root_path, MAX_MANIFEST_FRAME_BYTES)?;
            let existing = CasManifest::decode_frame(&existing_frame)?;
            if existing.root != manifest.root
                || existing.total_bytes != manifest.total_bytes
                || existing.levels != manifest.levels
                || existing.raw_sha256 != manifest.raw_sha256
                || existing.chunks != manifest.chunks
            {
                return Err(CasError::Persist(PersistFault::VerificationFailed {
                    detail: format!(
                        "existing CAS root `{root_name}` disagrees with candidate content manifest"
                    ),
                }));
            }
            Ok(())
        };
        if fs.path_present(&root_path) {
            verify_existing_content(fs)?;
            fs.flush_file(&root_path, mode)?;
            fs.flush_dir(&self.roots_dir, fs.flush_mode())?;
        } else {
            match publish_durable_with_fs(
                fs,
                &self.roots_dir,
                &root_name,
                &frame,
                IntegrityCheck::Blake3(frame_digest),
                DurabilityClass::Durable,
                true,
            ) {
                // The durable publisher also syncs the directory on deduplication.
                Ok(_) => {}
                Err(err) => {
                    let is_existing_digest_mismatch = matches!(
                        &err,
                        PersistFault::VerificationFailed { detail }
                            if detail.starts_with(fpline_runtime::storage::EXISTING_DURABLE_FILE_PREFIX)
                    );
                    if is_existing_digest_mismatch && fs.path_present(&root_path) {
                        verify_existing_content(fs)?;
                        fs.flush_file(&root_path, mode)?;
                        fs.flush_dir(&self.roots_dir, fs.flush_mode())?;
                    } else {
                        return Err(err.into());
                    }
                }
            }
        }
        self.published_roots.insert(manifest.root);

        let committed = ObSealRecord {
            status: ObSealStatus::Committed,
            ..existing
        };
        self.write_obligation_with_fs(fs, &committed)?;
        self.obligations.insert(obligation_id.to_owned(), committed);
        Ok(())
    }

    /// Full stage -> verify -> root-last publish -> OB-SEAL commit in one call.
    pub fn put_bytes_with_fs<F: DurableFs>(
        &mut self,
        fs: &mut F,
        bytes: &[u8],
        provenance: Option<RawProvenance>,
    ) -> Result<(CasManifest, String), CasError> {
        let (manifest, obligation_id) = self.stage_bytes_with_fs(fs, bytes, provenance)?;
        self.commit_root_with_fs(fs, &manifest, &obligation_id)?;
        Ok((manifest, obligation_id))
    }

    /// Abort a live `OB-SEAL` staged set exactly once so its uncommitted root remains invisible.
    pub fn abort_seal(&mut self, obligation_id: &str) -> Result<(), CasError> {
        self.verify_pinned_dirs()?;
        let mut fs = OsDurableFs::new();
        self.abort_seal_with_fs(&mut fs, obligation_id)
    }

    pub fn abort_seal_with_fs<F: DurableFs>(
        &mut self,
        fs: &mut F,
        obligation_id: &str,
    ) -> Result<(), CasError> {
        let _guard = self.lock_mutation()?;
        self.abort_locked(fs, obligation_id)
    }

    fn abort_locked<F: DurableFs>(&mut self, fs: &mut F, obligation_id: &str) -> Result<(), CasError> {
        let existing = self.live_seal(fs, obligation_id)?;
        let aborted = ObSealRecord {
            status: ObSealStatus::Aborted,
            ..existing
        };
        self.write_obligation_with_fs(fs, &aborted)?;
        self.obligations.insert(obligation_id.to_owned(), aborted);
        Ok(())
    }

    /// Read and cryptographically verify a published manifest and all its chunk bytes
    /// (verifying BOTH every chunk BLAKE3, the Merkle root, AND the complete raw SHA-256).
    pub fn get_verified(&self, root: Digest) -> Result<(CasManifest, Vec<u8>), CasError> {
        self.verify_pinned_dirs()?;
        let fs = OsDurableFs::new();
        self.get_verified_with_fs(&fs, root)
    }

    pub fn get_verified_with_fs<F: DurableFs>(
        &self,
        fs: &F,
        root: Digest,
    ) -> Result<(CasManifest, Vec<u8>), CasError> {
        let manifest = self.read_manifest(fs, root)?;
        let mut payload = Vec::new();
        Self::visit_verified_chunks(&self.chunks_dir, fs, &manifest, |chunk_bytes| {
            payload.try_reserve(chunk_bytes.len()).map_err(|e| CasError::Io {
                detail: format!("unable to allocate verified CAS payload: {e}"),
            })?;
            payload.extend_from_slice(chunk_bytes);
            Ok(())
        })?;
        Ok((manifest, payload))
    }

    /// Verify the complete object without retaining its payload. Checks the
    /// root, every ordered chunk and the complete raw SHA-256 in bounded memory.
    pub fn verify_object(&self, root: Digest) -> Result<CasManifest, CasError> {
        self.verify_object_with_fs(&OsDurableFs::new(), root)
    }

    pub fn verify_object_with_fs<F: DurableFs + ?Sized>(
        &self,
        fs: &F,
        root: Digest,
    ) -> Result<CasManifest, CasError> {
        let manifest = self.read_manifest(fs, root)?;
        Self::visit_verified_chunks(&self.chunks_dir, fs, &manifest, |_| Ok(()))?;
        Ok(manifest)
    }

    /// Open a bounded-memory reader only after the entire object has passed
    /// verification. Each chunk is checked again before its bytes are returned,
    /// so a later disk mutation cannot escape as unverified output.
    pub fn open_verified(&self, root: Digest) -> Result<VerifiedObjectReader<'_>, CasError> {
        VerifiedObjectReader::open(self, ReaderFs::Os(OsDurableFs::new()), root)
    }

    pub fn open_verified_with_fs<'a, F: DurableFs>(
        &'a self,
        fs: &'a F,
        root: Digest,
    ) -> Result<VerifiedObjectReader<'a>, CasError> {
        VerifiedObjectReader::open(self, ReaderFs::Borrowed(fs), root)
    }

    fn read_manifest<F: DurableFs + ?Sized>(
        &self,
        fs: &F,
        root: Digest,
    ) -> Result<CasManifest, CasError> {
        let root_path = self.root_path(root);
        if !fs.path_present(&root_path) {
            return Err(CasError::MissingRoot { root });
        }
        let raw_manifest = fs.read_bytes_bounded(&root_path, MAX_MANIFEST_FRAME_BYTES)?;
        let manifest = CasManifest::decode_frame(&raw_manifest)?;
        if manifest.root != root {
            return Err(CasError::MerkleRootMismatch {
                expected: root,
                observed: manifest.root,
            });
        }

        Ok(manifest)
    }

    /// Internal staging visitor: no caller-visible output may be acknowledged
    /// until the final length and raw SHA-256 checks have succeeded.
    fn visit_verified_chunks<F: DurableFs + ?Sized>(
        chunks_dir: &Path,
        fs: &F,
        manifest: &CasManifest,
        mut visit: impl FnMut(&[u8]) -> Result<(), CasError>,
    ) -> Result<(), CasError> {
        let mut source_hash = hash::Sha256Hasher::new();
        let mut total_bytes = 0_u64;
        for chunk in &manifest.chunks {
            let chunk_bytes = Self::read_verified_chunk_at(chunks_dir, fs, manifest.root, chunk)?;
            total_bytes = total_bytes.checked_add(u64::from(chunk.byte_len))
                .ok_or(CasError::Codec(CodecError::InvalidField("total_bytes")))?;
            source_hash.update(&chunk_bytes)
                .map_err(|_| CasError::Codec(CodecError::InvalidField("total_bytes")))?;
            visit(&chunk_bytes)?;
        }
        if total_bytes != manifest.total_bytes {
            return Err(CasError::Codec(CodecError::InvalidField("total_bytes")));
        }

        let observed_sha = source_hash.finalize();
        if observed_sha != manifest.raw_sha256 {
            return Err(CasError::RawSha256Mismatch {
                expected_hex: manifest.raw_sha256_hex(),
                observed_hex: bytes_to_hex(&observed_sha),
            });
        }
        Ok(())
    }

    pub(crate) fn read_verified_chunk<F: DurableFs + ?Sized>(
        &self,
        fs: &F,
        root: Digest,
        chunk: &ChunkRef,
    ) -> Result<Vec<u8>, CasError> {
        Self::read_verified_chunk_at(&self.chunks_dir, fs, root, chunk)
    }

    fn read_verified_chunk_at<F: DurableFs + ?Sized>(
        chunks_dir: &Path,
        fs: &F,
        root: Digest,
        chunk: &ChunkRef,
    ) -> Result<Vec<u8>, CasError> {
        if chunk.byte_len as usize > CHUNK_SIZE {
            return Err(CasError::Codec(CodecError::InvalidField("chunk.byte_len")));
        }
        let chunk_path = Self::chunk_path_in(chunks_dir, chunk.digest);
        if !fs.path_present(&chunk_path) {
            return Err(CasError::MissingChunk { root, chunk: chunk.digest });
        }
        if !fs.exists(&chunk_path) {
            return Err(CasError::Persist(PersistFault::VerificationFailed {
                detail: format!("refusing symlink or non-regular file `{}`", chunk_path.display()),
            }));
        }
        let bytes = fs.read_bytes_bounded(&chunk_path, chunk.byte_len as usize)?;
        if u32::try_from(bytes.len()) != Ok(chunk.byte_len) {
            return Err(CasError::Codec(CodecError::InvalidField("chunk.byte_len")));
        }
        let observed = chunk_content_digest(&bytes);
        if observed != chunk.digest {
            return Err(CasError::ChunkDigestMismatch { expected: chunk.digest, observed });
        }
        Ok(bytes)
    }

    /// Check the caller's anchors and the loaded live seals. Collection also
    /// validates the inventory against storage under the journal lock.
    pub fn verify_collectable(
        &self,
        root: Digest,
        anchors: &[AnchorRetention],
    ) -> Result<(), CasError> {
        for anchor in anchors {
            if anchor.roots.contains(&root) {
                return Err(CasError::AnchorProtected {
                    root,
                    anchor_id: anchor.anchor_id.clone(),
                });
            }
        }
        if let Some(seal) = self.obligations.values().find(|r| {
            r.status == ObSealStatus::Live && r.root == root
        }) {
            return Err(CasError::SealProtected {
                root, obligation_id: seal.obligation_id.clone(),
            });
        }
        Ok(())
    }

    // A new peer root can share a chunk with an old orphan. Never sweep using
    // a snapshot that missed that root or a newly staged seal. The caller must
    // refresh both its inventory and its anchor cut before retrying.
    fn verify_gc_inventory<F: DurableFs>(&self, fs: &F) -> Result<(), CasError> {
        let stale = || CasError::Persist(PersistFault::VerificationFailed {
            detail: "CAS inventory changed; reload and refresh anchors before collection".into(),
        });
        for (dir, suffix) in [(&self.journal_dir, ".obseal"), (&self.roots_dir, ".root")] {
            for path in read_dir_sorted(dir)? {
                let name = path.file_name().and_then(|v| v.to_str()).ok_or_else(stale)?;
                if name.starts_with('.') {
                    continue;
                }
                if let Some(key) = name.strip_suffix(suffix) {
                    let known = if suffix == ".obseal" {
                        self.obligations.contains_key(key)
                    } else {
                        Digest::parse_hex(key).is_ok_and(|root| self.published_roots.contains(&root))
                    };
                    if !known {
                        return Err(stale());
                    }
                }
            }
        }
        for (id, rec) in &self.obligations {
            if self.read_seal(fs, id)? != *rec {
                return Err(stale());
            }
        }
        Ok(())
    }

    /// Reachability garbage collection preserving EVERY object reachable from:
    /// - any anchor (old OR current) in `anchors`, AND
    /// - any `Live` `OB-SEAL` staged obligation.
    ///
    /// Unlinks unreachable roots and chunks durably (flushing containing directories).
    pub fn gc_by_reachability(
        &mut self,
        anchors: &[AnchorRetention],
    ) -> Result<GcReport, CasError> {
        self.verify_pinned_dirs()?;
        let mut fs = OsDurableFs::new();
        self.gc_by_reachability_with_fs(&mut fs, anchors)
    }

    pub fn gc_by_reachability_with_fs<F: DurableFs>(
        &mut self,
        fs: &mut F,
        anchors: &[AnchorRetention],
    ) -> Result<GcReport, CasError> {
        let _guard = self.lock_mutation()?;
        self.verify_gc_inventory(fs)?;
        let mut retained_roots = BTreeSet::new();
        let mut retained_chunks = BTreeSet::new();

        // 1. Retain every root named by any anchor (old or current).
        for anchor in anchors {
            retained_roots.extend(anchor.roots.iter().copied());
        }

        // 2. Retain every root & chunk belonging to a LIVE OB-SEAL obligation.
        for rec in self.obligations.values() {
            if rec.status == ObSealStatus::Live {
                if self.published_roots.contains(&rec.root) {
                    retained_roots.insert(rec.root);
                }
                for &chunk in &rec.chunks {
                    if self.published_chunks.contains(&chunk) {
                        retained_chunks.insert(chunk);
                    }
                }
            }
        }

        // 3. Prove the entire retained closure before the first unlink.
        // Staging may be incomplete, but an anchored root must be readable.
        for &root in &retained_roots {
            let manifest = self.verify_object_with_fs(fs, root)?;
            for chunk in &manifest.chunks {
                retained_chunks.insert(chunk.digest);
            }
        }

        self.verify_pinned_dirs()?;
        // 4. Collect unreachable roots first, then unreachable chunks, flushing dirs.
        let mut collected_roots = BTreeSet::new();
        let all_roots: Vec<Digest> = self.published_roots.iter().copied().collect();
        for root in all_roots {
            if !retained_roots.contains(&root) {
                let name = format!("{}.root", root.to_hex());
                unlink_durable_with_fs(fs, &self.roots_dir, &name)?;
                self.published_roots.remove(&root);
                collected_roots.insert(root);
            }
        }

        let mut collected_chunks = BTreeSet::new();
        let all_chunks: Vec<Digest> = self.published_chunks.iter().copied().collect();
        for chunk in all_chunks {
            if !retained_chunks.contains(&chunk) {
                let name = format!("{}.chunk", chunk.to_hex());
                unlink_durable_with_fs(fs, &self.chunks_dir, &name)?;
                self.published_chunks.remove(&chunk);
                collected_chunks.insert(chunk);
            }
        }

        let reachability_digest = compute_reachability_digest(&retained_roots, &retained_chunks);
        Ok(GcReport {
            retained_roots,
            retained_chunks,
            collected_roots,
            collected_chunks,
            reachability_digest,
        })
    }

    fn write_obligation_with_fs<F: DurableFs>(
        &self,
        fs: &mut F,
        rec: &ObSealRecord,
    ) -> Result<(), CasError> {
        self.verify_pinned_dirs()?;
        let frame = rec.encode_frame()?;
        let digest = hash::hash(&frame);
        let name = format!("{}.obseal", rec.obligation_id);
        publish_durable_with_fs(
            fs,
            &self.journal_dir,
            &name,
            &frame,
            IntegrityCheck::Blake3(digest),
            DurabilityClass::Durable,
            rec.status == ObSealStatus::Live,
        )?;
        Ok(())
    }
}

fn compute_reachability_digest(roots: &BTreeSet<Digest>, chunks: &BTreeSet<Digest>) -> Digest {
    let mut h = hash::Hasher::new();
    h.update(b"fpline.cas.reachability.v1\0");
    h.update(&(roots.len() as u64).to_le_bytes());
    for r in roots {
        h.update(r.as_bytes());
    }
    h.update(&(chunks.len() as u64).to_le_bytes());
    for c in chunks {
        h.update(c.as_bytes());
    }
    h.finalize()
}

fn read_dir_sorted(dir: &Path) -> Result<Vec<PathBuf>, CasError> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| CasError::Io {
        detail: format!("failed reading directory `{}`: {e}", dir.display()),
    })? {
        let entry = entry.map_err(|e| CasError::Io {
            detail: e.to_string(),
        })?;
        out.push(entry.path());
    }
    out.sort();
    Ok(out)
}

fn read_u8(buf: &[u8], cursor: &mut usize) -> Result<u8, CasError> {
    let Some(&b) = buf.get(*cursor) else {
        return Err(CasError::Codec(CodecError::Truncated {
            needed: *cursor + 1,
            available: buf.len(),
        }));
    };
    *cursor += 1;
    Ok(b)
}

fn read_array<const N: usize>(buf: &[u8], cursor: &mut usize) -> Result<[u8; N], CasError> {
    let end = cursor.saturating_add(N);
    if end > buf.len() {
        return Err(CasError::Codec(CodecError::Truncated {
            needed: end,
            available: buf.len(),
        }));
    }
    let mut out = [0u8; N];
    out.copy_from_slice(&buf[*cursor..end]);
    *cursor = end;
    Ok(out)
}

fn write_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u32).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn read_str(buf: &[u8], cursor: &mut usize) -> Result<String, CasError> {
    let len = u32::from_le_bytes(read_array::<4>(buf, cursor)?) as usize;
    let end = cursor.saturating_add(len);
    if end > buf.len() {
        return Err(CasError::Codec(CodecError::Truncated {
            needed: end,
            available: buf.len(),
        }));
    }
    let s = std::str::from_utf8(&buf[*cursor..end])
        .map_err(|_| CasError::Codec(CodecError::InvalidUtf8))?
        .to_owned();
    *cursor = end;
    Ok(s)
}
