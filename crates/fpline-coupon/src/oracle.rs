//! CAS-pinned `FMT-ORACLE-1` oracle store (BD-041, §51.3, INV-COUP-02, INV-COUP-07).
//!
//! Oracles are content-addressed in `fpline-object` CAS (`FMT-CAS-1`), carry mandatory
//! independent provenance (`reviewer != captured_by`), reject candidate-generated expected
//! values, require `cfr_edition` for regulation-derived oracles, and tombstone superseded
//! versions without deleting or overwriting historical evidence.

use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use fpline_core::Digest;
use fpline_core::hash::Hasher;
use fpline_formats::frame::{self, VersionPolicy};
use fpline_object::{CasError, CasStore};

const FMT_ORACLE_INDEX_KIND: u16 = 0x0AC1;
const ORACLE_INDEX_VERSION: VersionPolicy = VersionPolicy::initial();
const MAX_ORACLE_INDEX_BYTES: usize = 16 * 1024 * 1024;
static ORACLE_STAGE_NONCE: AtomicU64 = AtomicU64::new(1);

/// Default M0 fixture-bytes budget (64 MiB).
pub const DEFAULT_FIXTURE_BUDGET_BYTES: u64 = 64 * 1024 * 1024;

/// Candidate binary/crate names prohibited in oracle generation commands (anti-circularity).
const FORBIDDEN_CANDIDATE_TOKENS: &[&str] = &[
    "fpline",
    "fplined",
    "fpline-ratebase",
    "fpline-regscreen",
    "fpline-cos",
    "fpline-tariff",
    "fpline-hydro",
    "fpline-liquids",
    "cargo run",
];

/// `FMT-ORACLE-1` capture provenance record stored alongside CAS oracle bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OracleCaptureRecord {
    pub oracle_id: String,
    pub version: u32,
    pub source: String,
    pub retrieved_at: String,
    pub publisher_version: String,
    pub licence: String,
    pub inputs_digest: [u8; 32],
    pub outputs_digest: [u8; 32],
    pub command: String,
    pub captured_by: String,
    pub reviewer: String,
    pub cohort_ids: Vec<String>,
    pub cfr_edition: Option<String>,
    pub regulation_derived: bool,
    pub bead_ref: Option<String>,
    pub erratum_reason: Option<String>,
    pub tombstoned_by_version: Option<u32>,
    pub payload_bytes: u64,
}

impl OracleCaptureRecord {
    /// Validate every `FMT-ORACLE-1` provenance invariant before pinning or verification.
    pub fn validate(&self) -> Result<(), OracleError> {
        if self.oracle_id.trim().is_empty() {
            return Err(OracleError::IncompleteCapture("oracle_id is empty".into()));
        }
        if self.version == 0 {
            return Err(OracleError::IncompleteCapture("version must be >= 1".into()));
        }
        if self.source.trim().is_empty() {
            return Err(OracleError::IncompleteCapture("source is empty".into()));
        }
        if self.retrieved_at.trim().is_empty() {
            return Err(OracleError::IncompleteCapture("retrieved_at is empty".into()));
        }
        if self.publisher_version.trim().is_empty() {
            return Err(OracleError::IncompleteCapture("publisher_version is empty".into()));
        }
        if self.licence.trim().is_empty() {
            return Err(OracleError::IncompleteCapture("licence is empty".into()));
        }
        if self.command.trim().is_empty() {
            return Err(OracleError::IncompleteCapture("command is empty".into()));
        }
        if self.captured_by.trim().is_empty() {
            return Err(OracleError::IncompleteCapture("captured_by is empty".into()));
        }
        if self.reviewer.trim().is_empty() {
            return Err(OracleError::IncompleteCapture("reviewer is empty".into()));
        }
        if self.cohort_ids.len() > 4096 {
            return Err(OracleError::IncompleteCapture(
                "cohort_ids count exceeds 4096 bound".into(),
            ));
        }
        if self.captured_by.trim() == self.reviewer.trim() {
            return Err(OracleError::SelfReviewed {
                oracle_id: self.oracle_id.clone(),
                actor: self.captured_by.clone(),
            });
        }
        let lower_cmd = self.command.to_ascii_lowercase();
        let tokens: Vec<&str> = lower_cmd
            .split(|c: char| c.is_whitespace() || matches!(c, '|' | ';' | '&' | '(' | ')' | '\'' | '"'))
            .filter(|t| !t.is_empty())
            .collect();
        for forbidden in FORBIDDEN_CANDIDATE_TOKENS {
            let matched = if forbidden.contains(' ') {
                lower_cmd.contains(forbidden)
            } else {
                tokens.iter().any(|t| {
                    let base = t.rsplit('/').next().unwrap_or(t);
                    base == *forbidden
                        || base.strip_suffix(".exe") == Some(*forbidden)
                        || base.starts_with(&format!("{forbidden}_"))
                }) || lower_cmd.contains(&format!("{forbidden}-"))
            };
            if matched {
                return Err(OracleError::CandidateGenerated {
                    oracle_id: self.oracle_id.clone(),
                    command: self.command.clone(),
                });
            }
        }
        if self.regulation_derived
            && self
                .cfr_edition
                .as_deref()
                .is_none_or(|e| e.trim().is_empty())
        {
            return Err(OracleError::MissingCfrEdition {
                oracle_id: self.oracle_id.clone(),
            });
        }
        if self.version > 1
            && (self.bead_ref.as_deref().is_none_or(|b| b.trim().is_empty())
                || self
                    .erratum_reason
                    .as_deref()
                    .is_none_or(|r| r.trim().is_empty()))
        {
            return Err(OracleError::ErratumMetadataMissing {
                oracle_id: self.oracle_id.clone(),
                version: self.version,
            });
        }
        Ok(())
    }

    /// Deterministic collision-free BLAKE3 digest of this capture record metadata.
    #[must_use]
    pub fn record_digest(&self) -> [u8; 32] {
        fn push_lp(h: &mut Hasher, s: &str) {
            h.update(&(s.len() as u32).to_le_bytes());
            h.update(s.as_bytes());
        }
        let mut h = Hasher::new();
        h.update(b"fpline.oracle.capture.v2\0");
        push_lp(&mut h, &self.oracle_id);
        h.update(&self.version.to_le_bytes());
        push_lp(&mut h, &self.source);
        push_lp(&mut h, &self.retrieved_at);
        push_lp(&mut h, &self.publisher_version);
        push_lp(&mut h, &self.licence);
        h.update(&self.inputs_digest);
        h.update(&self.outputs_digest);
        push_lp(&mut h, &self.command);
        push_lp(&mut h, &self.captured_by);
        push_lp(&mut h, &self.reviewer);
        h.update(&(self.cohort_ids.len() as u32).to_le_bytes());
        for cohort in &self.cohort_ids {
            push_lp(&mut h, cohort);
        }
        h.update(&[u8::from(self.regulation_derived)]);
        match &self.cfr_edition {
            Some(cfr) => {
                h.update(&[1]);
                push_lp(&mut h, cfr);
            }
            None => {
                h.update(&[0]);
            }
        }
        match &self.bead_ref {
            Some(b) => {
                h.update(&[1]);
                push_lp(&mut h, b);
            }
            None => {
                h.update(&[0]);
            }
        }
        match &self.erratum_reason {
            Some(r) => {
                h.update(&[1]);
                push_lp(&mut h, r);
            }
            None => {
                h.update(&[0]);
            }
        }
        *h.finalize().as_bytes()
    }
}

/// Verified oracle payload + capture record returned by `OracleStore::verify_and_read`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerifiedOracle {
    pub record: OracleCaptureRecord,
    pub inputs: Vec<u8>,
    pub outputs: Vec<u8>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OracleError {
    IncompleteCapture(String),
    SelfReviewed { oracle_id: String, actor: String },
    CandidateGenerated { oracle_id: String, command: String },
    MissingCfrEdition { oracle_id: String },
    ErratumMetadataMissing { oracle_id: String, version: u32 },
    VersionAlreadyExists { oracle_id: String, version: u32 },
    OracleNotFound { oracle_id: String, version: u32 },
    TamperedPayload { oracle_id: String, version: u32, detail: String },
    FixtureBudgetExceeded { used_bytes: u64, budget_bytes: u64 },
    StoreLocked { path: String },
    EmptyStore,
    Cas(String),
}

impl fmt::Display for OracleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IncompleteCapture(m) => write!(f, "incomplete FMT-ORACLE-1 capture: {m}"),
            Self::SelfReviewed { oracle_id, actor } => {
                write!(f, "oracle '{oracle_id}' violates reviewer != captured_by (actor '{actor}')")
            }
            Self::CandidateGenerated { oracle_id, command } => {
                write!(f, "oracle '{oracle_id}' appears candidate-generated (command: '{command}')")
            }
            Self::MissingCfrEdition { oracle_id } => {
                write!(f, "regulation-derived oracle '{oracle_id}' requires cfr_edition (INV-COUP-07)")
            }
            Self::ErratumMetadataMissing { oracle_id, version } => write!(
                f,
                "oracle '{oracle_id}' v{version} erratum requires bead_ref and erratum_reason"
            ),
            Self::VersionAlreadyExists { oracle_id, version } => write!(
                f,
                "oracle '{oracle_id}' v{version} already pinned; never overwrite in place (INV-COUP-02)"
            ),
            Self::OracleNotFound { oracle_id, version } => {
                write!(f, "oracle '{oracle_id}' v{version} not found")
            }
            Self::TamperedPayload {
                oracle_id,
                version,
                detail,
            } => write!(f, "oracle '{oracle_id}' v{version} failed integrity verification: {detail}"),
            Self::FixtureBudgetExceeded {
                used_bytes,
                budget_bytes,
            } => write!(
                f,
                "fixture budget exceeded: {used_bytes} bytes > {budget_bytes} bytes"
            ),
            Self::StoreLocked { path } => write!(
                f,
                "oracle store '{path}' is already locked by another active handle"
            ),
            Self::EmptyStore => write!(
                f,
                "oracle store has zero active pinned oracles (GATE-COUP-01 forbids vacuous pass)"
            ),
            Self::Cas(m) => write!(f, "CAS storage error: {m}"),
        }
    }
}

impl std::error::Error for OracleError {}

impl From<CasError> for OracleError {
    fn from(value: CasError) -> Self {
        Self::Cas(value.to_string())
    }
}

/// Content-addressed oracle repository backed by `fpline-object::CasStore`.
pub struct OracleStore {
    root_dir: PathBuf,
    _store_lock: File,
    #[cfg(unix)]
    pinned_root_id: (u64, u64),
    #[cfg(unix)]
    pinned_lock_id: (u64, u64),
    cas: CasStore,
    records: BTreeMap<(String, u32), OracleCaptureRecord>,
    active_version: BTreeMap<String, u32>,
    fixture_budget_bytes: u64,
    fixture_used_bytes: u64,
}

impl OracleStore {
    pub fn open(cas_root: &Path, fixture_budget_bytes: u64) -> Result<Self, OracleError> {
        if cas_root.as_os_str().is_empty()
            || cas_root
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err(OracleError::Cas(format!(
                "refusing empty or parent-traversal oracle root `{}`",
                cas_root.display()
            )));
        }
        let root_dir: PathBuf = cas_root.components().collect();
        let root_meta = match fs::symlink_metadata(&root_dir) {
            Ok(m) if !m.file_type().is_symlink() && m.file_type().is_dir() => m,
            Ok(_) => {
                return Err(OracleError::Cas(format!(
                    "refusing symlink or non-directory oracle root `{}`",
                    root_dir.display()
                )));
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                match fs::create_dir_all(&root_dir) {
                    Ok(()) => {}
                    Err(ce) if ce.kind() == std::io::ErrorKind::AlreadyExists => {}
                    Err(ce) => {
                        return Err(OracleError::Cas(format!(
                            "create oracle root `{}`: {ce}",
                            root_dir.display()
                        )));
                    }
                }
                let post = fs::symlink_metadata(&root_dir).map_err(|se| {
                    OracleError::Cas(format!("stat oracle root `{}`: {se}", root_dir.display()))
                })?;
                if post.file_type().is_symlink() || !post.file_type().is_dir() {
                    return Err(OracleError::Cas(format!(
                        "refusing symlink or non-directory oracle root `{}`",
                        root_dir.display()
                    )));
                }
                post
            }
            Err(e) => {
                return Err(OracleError::Cas(format!(
                    "stat oracle root `{}`: {e}",
                    root_dir.display()
                )));
            }
        };
        #[cfg(unix)]
        let pinned_root_id = {
            use std::os::unix::fs::MetadataExt;
            (root_meta.dev(), root_meta.ino())
        };
        #[cfg(not(unix))]
        let _ = root_meta;
        let lock_path = root_dir.join(".oracle.lock");
        if let Ok(m) = fs::symlink_metadata(&lock_path)
            && (m.file_type().is_symlink() || !m.file_type().is_file())
        {
            return Err(OracleError::Cas(format!(
                "refusing symlink or non-regular oracle lock `{}`",
                lock_path.display()
            )));
        }
        let mut lock_opts = OpenOptions::new();
        lock_opts.create(true).read(true).write(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            lock_opts.custom_flags(unix_nofollow_nonblock_flags());
        }
        let lock_file = lock_opts
            .open(&lock_path)
            .map_err(|e| OracleError::Cas(format!("open oracle lock: {e}")))?;
        let fm = lock_file
            .metadata()
            .map_err(|e| OracleError::Cas(format!("fstat oracle lock: {e}")))?;
        if !fm.file_type().is_file() {
            return Err(OracleError::Cas(format!(
                "refusing non-regular oracle lock `{}`",
                lock_path.display()
            )));
        }
        lock_file.try_lock().map_err(|_| OracleError::StoreLocked {
            path: root_dir.display().to_string(),
        })?;
        #[cfg(unix)]
        let pinned_lock_id = {
            use std::os::unix::fs::MetadataExt;
            let rm_post = fs::symlink_metadata(&root_dir)
                .map_err(|e| OracleError::Cas(format!("post-lock stat oracle root: {e}")))?;
            if rm_post.file_type().is_symlink()
                || !rm_post.file_type().is_dir()
                || (rm_post.dev(), rm_post.ino()) != pinned_root_id
            {
                return Err(OracleError::Cas(format!(
                    "oracle root replaced during open `{}`",
                    root_dir.display()
                )));
            }
            let sm = fs::symlink_metadata(&lock_path)
                .map_err(|e| OracleError::Cas(format!("post-lock stat oracle lock: {e}")))?;
            if sm.file_type().is_symlink()
                || !sm.file_type().is_file()
                || (sm.dev(), sm.ino()) != (fm.dev(), fm.ino())
            {
                return Err(OracleError::Cas(format!(
                    "oracle lock replaced during open `{}`",
                    lock_path.display()
                )));
            }
            (fm.dev(), fm.ino())
        };
        let cas = CasStore::open(&root_dir)?;
        let mut store = Self {
            root_dir,
            _store_lock: lock_file,
            #[cfg(unix)]
            pinned_root_id,
            #[cfg(unix)]
            pinned_lock_id,
            cas,
            records: BTreeMap::new(),
            active_version: BTreeMap::new(),
            fixture_budget_bytes,
            fixture_used_bytes: 0,
        };
        store.reload_index()?;
        Ok(store)
    }

    fn verify_pinned_root(&self) -> Result<(), OracleError> {
        let rm = fs::symlink_metadata(&self.root_dir)
            .map_err(|e| OracleError::Cas(format!("stat oracle dir: {e}")))?;
        if rm.file_type().is_symlink() || !rm.file_type().is_dir() {
            return Err(OracleError::Cas(format!(
                "refusing symlink or non-directory oracle root `{}`",
                self.root_dir.display()
            )));
        }
        let lock_path = self.root_dir.join(".oracle.lock");
        let lm = fs::symlink_metadata(&lock_path)
            .map_err(|e| OracleError::Cas(format!("stat oracle lock: {e}")))?;
        if lm.file_type().is_symlink() || !lm.file_type().is_file() {
            return Err(OracleError::Cas(format!(
                "refusing symlink or non-regular oracle lock `{}`",
                lock_path.display()
            )));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if (rm.dev(), rm.ino()) != self.pinned_root_id {
                return Err(OracleError::Cas(format!(
                    "oracle root directory identity changed since open `{}`",
                    self.root_dir.display()
                )));
            }
            if (lm.dev(), lm.ino()) != self.pinned_lock_id {
                return Err(OracleError::Cas(format!(
                    "oracle lock identity changed since open `{}`",
                    lock_path.display()
                )));
            }
        }
        Ok(())
    }

    fn root_dir_still_pinned(&self) -> bool {
        let Ok(rm) = fs::symlink_metadata(&self.root_dir) else {
            return false;
        };
        if rm.file_type().is_symlink() || !rm.file_type().is_dir() {
            return false;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            (rm.dev(), rm.ino()) == self.pinned_root_id
        }
        #[cfg(not(unix))]
        {
            true
        }
    }

    fn index_path(&self) -> PathBuf {
        self.root_dir.join("oracles.fpln")
    }

    fn reload_index(&mut self) -> Result<(), OracleError> {
        self.verify_pinned_root()?;
        let path = self.index_path();
        let Some(raw) = read_regular_bounded_opt(&path, MAX_ORACLE_INDEX_BYTES.saturating_add(4096))? else {
            return Ok(());
        };
        let decoded = frame::decode(
            &raw,
            FMT_ORACLE_INDEX_KIND,
            ORACLE_INDEX_VERSION,
            MAX_ORACLE_INDEX_BYTES,
        )
        .map_err(|e| OracleError::Cas(format!("decode oracle index: {e}")))?;
        let records = decode_oracle_records(decoded.body)
            .map_err(|e| OracleError::Cas(format!("parse oracle records: {e}")))?;
        self.records.clear();
        self.active_version.clear();
        self.fixture_used_bytes = 0;
        for rec in records {
            rec.validate()?;
            self.fixture_used_bytes = self.fixture_used_bytes.saturating_add(rec.payload_bytes);
            if rec.tombstoned_by_version.is_none() {
                let entry = self
                    .active_version
                    .entry(rec.oracle_id.clone())
                    .or_insert(rec.version);
                if rec.version > *entry {
                    *entry = rec.version;
                }
            }
            self.records.insert((rec.oracle_id.clone(), rec.version), rec);
        }
        Ok(())
    }

    fn persist_records(&self, records: &[&OracleCaptureRecord]) -> Result<(), OracleError> {
        let body = encode_oracle_records(records)?;
        let framed = frame::encode(
            FMT_ORACLE_INDEX_KIND,
            ORACLE_INDEX_VERSION.current(),
            &body,
            MAX_ORACLE_INDEX_BYTES,
        )
        .map_err(|e| OracleError::Cas(format!("encode oracle index: {e}")))?;
        self.verify_pinned_root()?;
        let mut staged = None;
        for _ in 0..64 {
            let nonce = ORACLE_STAGE_NONCE.fetch_add(1, Ordering::Relaxed);
            let candidate = self.root_dir.join(format!(
                ".oracles.fpln.staging.{}.{nonce}.tmp",
                std::process::id()
            ));
            match OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&candidate)
            {
                Ok(f) => {
                    staged = Some((candidate, f));
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => {
                    return Err(OracleError::Cas(format!(
                        "open oracle index staging: {e}"
                    )));
                }
            }
        }
        let (tmp, mut f) = staged.ok_or_else(|| {
            OracleError::Cas("oracle index staging path collision after 64 probes".into())
        })?;
        if let Err(e) = f.write_all(&framed).and_then(|()| f.sync_all()) {
            drop(f);
            if self.root_dir_still_pinned() {
                let _ = fs::remove_file(&tmp);
            }
            return Err(OracleError::Cas(format!("write oracle index staging: {e}")));
        }
        drop(f);
        if let Err(e) = self.verify_pinned_root() {
            if self.root_dir_still_pinned() {
                let _ = fs::remove_file(&tmp);
            }
            return Err(e);
        }
        if let Err(e) = fs::rename(&tmp, self.index_path()) {
            if self.root_dir_still_pinned() {
                let _ = fs::remove_file(&tmp);
            }
            return Err(OracleError::Cas(format!("rename oracle index: {e}")));
        }
        let mut dir_opts = OpenOptions::new();
        dir_opts.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            dir_opts.custom_flags(unix_nofollow_nonblock_flags());
        }
        let dir = dir_opts
            .open(&self.root_dir)
            .map_err(|e| OracleError::Cas(format!("open oracle dir for sync: {e}")))?;
        let dir_meta = dir
            .metadata()
            .map_err(|e| OracleError::Cas(format!("fstat oracle dir: {e}")))?;
        if !dir_meta.file_type().is_dir() {
            return Err(OracleError::Cas(format!(
                "refusing non-directory oracle root `{}`",
                self.root_dir.display()
            )));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if (dir_meta.dev(), dir_meta.ino()) != self.pinned_root_id {
                return Err(OracleError::Cas(format!(
                    "oracle root directory identity changed before sync `{}`",
                    self.root_dir.display()
                )));
            }
        }
        dir.sync_all()
            .map_err(|e| OracleError::Cas(format!("sync oracle dir: {e}")))?;
        Ok(())
    }

    #[must_use]
    pub fn fixture_used_bytes(&self) -> u64 {
        self.fixture_used_bytes
    }

    #[must_use]
    pub fn fixture_budget_bytes(&self) -> u64 {
        self.fixture_budget_bytes
    }

    #[must_use]
    pub fn cas_store(&self) -> &CasStore {
        &self.cas
    }

    /// Pin an independent oracle input+output pair into CAS with its `FMT-ORACLE-1` capture record.
    ///
    /// If an earlier version of `oracle_id` exists, the earlier version is **tombstoned**
    /// (`tombstoned_by_version = Some(new_version)`) while its CAS bytes and record remain
    /// intact for historical replay (`INV-COUP-02`).
    pub fn pin_oracle(
        &mut self,
        mut record: OracleCaptureRecord,
        inputs: &[u8],
        outputs: &[u8],
    ) -> Result<OracleCaptureRecord, OracleError> {
        self.verify_pinned_root()?;
        let key = (record.oracle_id.clone(), record.version);
        if self.records.contains_key(&key) {
            return Err(OracleError::VersionAlreadyExists {
                oracle_id: record.oracle_id,
                version: record.version,
            });
        }
        let added_bytes = (inputs.len().saturating_add(outputs.len())) as u64;
        let projected_used = self.fixture_used_bytes.saturating_add(added_bytes);
        if projected_used > self.fixture_budget_bytes {
            return Err(OracleError::FixtureBudgetExceeded {
                used_bytes: projected_used,
                budget_bytes: self.fixture_budget_bytes,
            });
        }

        // Validate capture record BEFORE writing any bytes to CAS so rejected captures never leave orphaned chunks.
        record.validate()?;
        if let Some(&prev_ver) = self.active_version.get(&record.oracle_id)
            && record.version <= prev_ver
        {
            return Err(OracleError::VersionAlreadyExists {
                oracle_id: record.oracle_id,
                version: record.version,
            });
        }

        // Verify caller-declared non-zero digests in memory BEFORE touching CAS so tampered captures
        // never leave orphaned chunks or OB-SEAL records on disk.
        let expected_in = *fpline_object::build_merkle_layout(inputs).root.as_bytes();
        let expected_out = *fpline_object::build_merkle_layout(outputs).root.as_bytes();
        if record.inputs_digest != [0u8; 32] && record.inputs_digest != expected_in {
            return Err(OracleError::TamperedPayload {
                oracle_id: record.oracle_id,
                version: record.version,
                detail: "caller-declared inputs_digest disagrees with pinned input bytes".into(),
            });
        }
        if record.outputs_digest != [0u8; 32] && record.outputs_digest != expected_out {
            return Err(OracleError::TamperedPayload {
                oracle_id: record.oracle_id,
                version: record.version,
                detail: "caller-declared outputs_digest disagrees with pinned output bytes".into(),
            });
        }

        let (in_manifest, _) = self.cas.put_bytes(inputs)?;
        let (out_manifest, _) = self.cas.put_bytes(outputs)?;
        let actual_in = *in_manifest.root.as_bytes();
        let actual_out = *out_manifest.root.as_bytes();
        record.inputs_digest = actual_in;
        record.outputs_digest = actual_out;
        record.payload_bytes = added_bytes;
        record.tombstoned_by_version = None;

        // Build candidate index view and persist durably BEFORE mutating in-memory state.
        let mut next_records = self.records.clone();
        if let Some(&prev_ver) = self.active_version.get(&record.oracle_id)
            && let Some(prev) = next_records.get_mut(&(record.oracle_id.clone(), prev_ver))
        {
            prev.tombstoned_by_version = Some(record.version);
        }
        next_records.insert(key, record.clone());
        let refs: Vec<&OracleCaptureRecord> = next_records.values().collect();
        self.persist_records(&refs)?;

        self.fixture_used_bytes = projected_used;
        self.active_version
            .insert(record.oracle_id.clone(), record.version);
        self.records = next_records;
        Ok(record)
    }

    /// Look up the active version of `oracle_id`.
    #[must_use]
    pub fn active_version(&self, oracle_id: &str) -> Option<u32> {
        self.active_version.get(oracle_id).copied()
    }

    /// Look up any version (active or tombstoned) for historical audit.
    #[must_use]
    pub fn get_record(&self, oracle_id: &str, version: u32) -> Option<&OracleCaptureRecord> {
        self.records.get(&(oracle_id.to_owned(), version))
    }

    /// Compiled `fpline oracle verify` core: validates capture metadata AND re-verifies CAS
    /// bytes against the pinned `inputs_digest` and `outputs_digest`. Any post-pin edit or
    /// corruption in CAS fails immediately.
    pub fn verify_and_read(
        &self,
        oracle_id: &str,
        version: u32,
    ) -> Result<VerifiedOracle, OracleError> {
        self.verify_pinned_root()?;
        let Some(record) = self.records.get(&(oracle_id.to_owned(), version)) else {
            return Err(OracleError::OracleNotFound {
                oracle_id: oracle_id.to_owned(),
                version,
            });
        };
        record.validate()?;

        let (_, inputs) = self
            .cas
            .get_verified(Digest::from_bytes(record.inputs_digest))
            .map_err(|e| OracleError::TamperedPayload {
                oracle_id: oracle_id.to_owned(),
                version,
                detail: format!("inputs CAS verification failed: {e}"),
            })?;
        let (_, outputs) = self
            .cas
            .get_verified(Digest::from_bytes(record.outputs_digest))
            .map_err(|e| OracleError::TamperedPayload {
                oracle_id: oracle_id.to_owned(),
                version,
                detail: format!("outputs CAS verification failed: {e}"),
            })?;
        Ok(VerifiedOracle {
            record: record.clone(),
            inputs,
            outputs,
        })
    }

    /// Verify 100% of active pinned oracles (`GATE-COUP-01` fixture coverage check).
    /// Refuses `OracleError::EmptyStore` when zero active oracles are pinned (no vacuous `Ok(0)`).
    pub fn verify_all_active(&self) -> Result<usize, OracleError> {
        self.verify_pinned_root()?;
        if self.active_version.is_empty() {
            return Err(OracleError::EmptyStore);
        }
        let mut verified = 0usize;
        for (id, &ver) in &self.active_version {
            let _ = self.verify_and_read(id, ver)?;
            verified += 1;
        }
        Ok(verified)
    }

    /// Verify pinned root, every declared `required_ids` entry against active pinned oracles
    /// (rejecting empty manifests, duplicate ids, or missing ids), and 100% of active oracles.
    pub fn verify_manifest(&self, required_ids: &[&str]) -> Result<usize, OracleError> {
        self.verify_pinned_root()?;
        if required_ids.is_empty() {
            return Err(OracleError::IncompleteCapture(
                "required oracle manifest must be non-empty".into(),
            ));
        }
        let mut seen = std::collections::BTreeSet::new();
        for &req in required_ids {
            if req.trim().is_empty() || !seen.insert(req) {
                return Err(OracleError::IncompleteCapture(format!(
                    "empty or duplicate oracle_id '{req}' in required manifest"
                )));
            }
            if !self.active_version.contains_key(req) {
                return Err(OracleError::OracleNotFound {
                    oracle_id: req.to_owned(),
                    version: 1,
                });
            }
        }
        self.verify_all_active()
    }
}

fn push_str(out: &mut Vec<u8>, s: &str) -> Result<(), OracleError> {
    let len = u32::try_from(s.len())
        .map_err(|_| OracleError::Cas("oracle index string exceeds u32 bound".to_owned()))?;
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(s.as_bytes());
    Ok(())
}

fn push_opt_str(out: &mut Vec<u8>, opt: Option<&str>) -> Result<(), OracleError> {
    match opt {
        Some(s) => {
            out.push(1);
            push_str(out, s)?;
        }
        None => out.push(0),
    }
    Ok(())
}

fn encode_oracle_records(records: &[&OracleCaptureRecord]) -> Result<Vec<u8>, OracleError> {
    let mut out = Vec::new();
    let count = u32::try_from(records.len())
        .map_err(|_| OracleError::Cas("oracle record count exceeds u32 bound".to_owned()))?;
    out.extend_from_slice(&count.to_le_bytes());
    for rec in records {
        push_str(&mut out, &rec.oracle_id)?;
        out.extend_from_slice(&rec.version.to_le_bytes());
        push_str(&mut out, &rec.source)?;
        push_str(&mut out, &rec.retrieved_at)?;
        push_str(&mut out, &rec.publisher_version)?;
        push_str(&mut out, &rec.licence)?;
        out.extend_from_slice(&rec.inputs_digest);
        out.extend_from_slice(&rec.outputs_digest);
        push_str(&mut out, &rec.command)?;
        push_str(&mut out, &rec.captured_by)?;
        push_str(&mut out, &rec.reviewer)?;
        let cohort_len = u32::try_from(rec.cohort_ids.len())
            .map_err(|_| OracleError::Cas("oracle cohort_ids exceeds u32 bound".to_owned()))?;
        out.extend_from_slice(&cohort_len.to_le_bytes());
        for c in &rec.cohort_ids {
            push_str(&mut out, c)?;
        }
        out.push(u8::from(rec.regulation_derived));
        push_opt_str(&mut out, rec.cfr_edition.as_deref())?;
        push_opt_str(&mut out, rec.bead_ref.as_deref())?;
        push_opt_str(&mut out, rec.erratum_reason.as_deref())?;
        match rec.tombstoned_by_version {
            Some(v) => {
                out.push(1);
                out.extend_from_slice(&v.to_le_bytes());
            }
            None => out.push(0),
        }
        out.extend_from_slice(&rec.payload_bytes.to_le_bytes());
    }
    Ok(out)
}

fn read_bytes<'a>(buf: &'a [u8], cur: &mut usize, n: usize) -> Result<&'a [u8], String> {
    let end = cur.saturating_add(n);
    if end > buf.len() {
        return Err(format!("truncated oracle index at offset {cur}"));
    }
    let slice = &buf[*cur..end];
    *cur = end;
    Ok(slice)
}

fn read_u8(buf: &[u8], cur: &mut usize) -> Result<u8, String> {
    Ok(read_bytes(buf, cur, 1)?[0])
}

fn read_u32(buf: &[u8], cur: &mut usize) -> Result<u32, String> {
    let b: [u8; 4] = read_bytes(buf, cur, 4)?
        .try_into()
        .map_err(|_| "u32 slice".to_owned())?;
    Ok(u32::from_le_bytes(b))
}

fn read_u64(buf: &[u8], cur: &mut usize) -> Result<u64, String> {
    let b: [u8; 8] = read_bytes(buf, cur, 8)?
        .try_into()
        .map_err(|_| "u64 slice".to_owned())?;
    Ok(u64::from_le_bytes(b))
}

fn read_str(buf: &[u8], cur: &mut usize) -> Result<String, String> {
    let len = read_u32(buf, cur)? as usize;
    let raw = read_bytes(buf, cur, len)?;
    std::str::from_utf8(raw)
        .map(ToOwned::to_owned)
        .map_err(|_| "invalid UTF-8 in oracle index".to_owned())
}

fn read_opt_str(buf: &[u8], cur: &mut usize) -> Result<Option<String>, String> {
    match read_u8(buf, cur)? {
        0 => Ok(None),
        1 => Ok(Some(read_str(buf, cur)?)),
        _ => Err("invalid option tag in oracle index".to_owned()),
    }
}

fn decode_oracle_records(buf: &[u8]) -> Result<Vec<OracleCaptureRecord>, String> {
    let mut cur = 0usize;
    let count = read_u32(buf, &mut cur)? as usize;
    if count > 100_000 {
        return Err("oracle index record count exceeds bound".to_owned());
    }
    let mut out = Vec::with_capacity(count.min(256));
    for _ in 0..count {
        let oracle_id = read_str(buf, &mut cur)?;
        let version = read_u32(buf, &mut cur)?;
        let source = read_str(buf, &mut cur)?;
        let retrieved_at = read_str(buf, &mut cur)?;
        let publisher_version = read_str(buf, &mut cur)?;
        let licence = read_str(buf, &mut cur)?;
        let inputs_digest: [u8; 32] = read_bytes(buf, &mut cur, 32)?
            .try_into()
            .map_err(|_| "inputs_digest".to_owned())?;
        let outputs_digest: [u8; 32] = read_bytes(buf, &mut cur, 32)?
            .try_into()
            .map_err(|_| "outputs_digest".to_owned())?;
        let command = read_str(buf, &mut cur)?;
        let captured_by = read_str(buf, &mut cur)?;
        let reviewer = read_str(buf, &mut cur)?;
        let cohort_count = read_u32(buf, &mut cur)? as usize;
        if cohort_count > 4096 {
            return Err("cohort count exceeds bound".to_owned());
        }
        let mut cohort_ids = Vec::with_capacity(cohort_count.min(64));
        for _ in 0..cohort_count {
            cohort_ids.push(read_str(buf, &mut cur)?);
        }
        let regulation_derived = match read_u8(buf, &mut cur)? {
            0 => false,
            1 => true,
            _ => return Err("invalid bool tag in oracle index".to_owned()),
        };
        let cfr_edition = read_opt_str(buf, &mut cur)?;
        let bead_ref = read_opt_str(buf, &mut cur)?;
        let erratum_reason = read_opt_str(buf, &mut cur)?;
        let tombstoned_by_version = match read_u8(buf, &mut cur)? {
            0 => None,
            1 => Some(read_u32(buf, &mut cur)?),
            _ => return Err("invalid tombstone tag in oracle index".to_owned()),
        };
        let payload_bytes = read_u64(buf, &mut cur)?;
        out.push(OracleCaptureRecord {
            oracle_id,
            version,
            source,
            retrieved_at,
            publisher_version,
            licence,
            inputs_digest,
            outputs_digest,
            command,
            captured_by,
            reviewer,
            cohort_ids,
            cfr_edition,
            regulation_derived,
            bead_ref,
            erratum_reason,
            tombstoned_by_version,
            payload_bytes,
        });
    }
    if cur != buf.len() {
        return Err("trailing bytes in oracle index".to_owned());
    }
    Ok(out)
}

pub(crate) fn read_regular_bounded_opt(path: &Path, max_bytes: usize) -> Result<Option<Vec<u8>>, OracleError> {
    let sm = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(OracleError::Cas(format!("stat oracle index: {e}"))),
        Ok(m) => m,
    };
    if sm.file_type().is_symlink() || !sm.file_type().is_file() {
        return Err(OracleError::Cas(format!(
            "refusing symlink or non-regular oracle index `{}`",
            path.display()
        )));
    }
    let mut opts = OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(unix_nofollow_nonblock_flags());
    }
    let file = opts
        .open(path)
        .map_err(|e| OracleError::Cas(format!("open oracle index: {e}")))?;
    let fm = file
        .metadata()
        .map_err(|e| OracleError::Cas(format!("fstat oracle index: {e}")))?;
    if !fm.file_type().is_file() {
        return Err(OracleError::Cas(format!(
            "refusing non-regular oracle index `{}`",
            path.display()
        )));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if (sm.dev(), sm.ino()) != (fm.dev(), fm.ino()) {
            return Err(OracleError::Cas(format!(
                "oracle index identity changed during open `{}`",
                path.display()
            )));
        }
    }
    if fm.len() > max_bytes as u64 {
        return Err(OracleError::Cas(format!(
            "oracle index exceeds {max_bytes}-byte limit"
        )));
    }
    let mut raw = Vec::new();
    file.take((max_bytes as u64).saturating_add(1))
        .read_to_end(&mut raw)
        .map_err(|e| OracleError::Cas(format!("read oracle index: {e}")))?;
    if raw.len() > max_bytes {
        return Err(OracleError::Cas(format!(
            "oracle index exceeds {max_bytes}-byte limit"
        )));
    }
    Ok(Some(raw))
}

#[cfg(unix)]
const fn unix_nofollow_nonblock_flags() -> i32 {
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
        0x0100 | 0x0004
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
        0o400000 | 0o4000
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
        0o100000 | 0o4000
    }
    #[cfg(all(
        any(target_os = "linux", target_os = "android"),
        any(target_arch = "mips", target_arch = "mips64")
    ))]
    {
        0o400000 | 0o200
    }
    #[cfg(all(
        any(target_os = "linux", target_os = "android"),
        any(target_arch = "sparc", target_arch = "sparc64")
    ))]
    {
        0o400000 | 0x4000
    }
    #[cfg(any(target_os = "illumos", target_os = "solaris"))]
    {
        0x20000 | 0x80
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
        compile_error!("unsupported Unix target for O_NOFOLLOW | O_NONBLOCK flags")
    }
}
