//! CAS-pinned `FMT-ORACLE-1` oracle store (BD-041, §51.3, INV-COUP-02, INV-COUP-07).
//!
//! Oracles are content-addressed in `fpline-object` CAS (`FMT-CAS-1`), carry mandatory
//! independent provenance (`reviewer != captured_by`), reject candidate-generated expected
//! values, require `cfr_edition` for regulation-derived oracles, and tombstone superseded
//! versions without deleting or overwriting historical evidence.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use fpline_core::Digest;
use fpline_core::hash::hash;
use fpline_formats::frame;
use fpline_object::CasStore;
pub use fpline_object::capture::{DEFAULT_FIXTURE_BUDGET_BYTES, OracleCaptureRecord, OracleError};
use fpline_object::capture::{
    FMT_ORACLE_INDEX_KIND, MAX_ORACLE_INDEX_BYTES, ORACLE_INDEX_VERSION, decode_index,
};
static ORACLE_STAGE_NONCE: AtomicU64 = AtomicU64::new(1);

/// Verified oracle payload + capture record returned by `OracleStore::verify_and_read`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerifiedOracle {
    pub record: OracleCaptureRecord,
    pub inputs: Vec<u8>,
    pub outputs: Vec<u8>,
}

/// Content-addressed oracle repository backed by `fpline-object::CasStore`.
pub struct OracleStore {
    root_dir: PathBuf,
    store_lock: File,
    #[cfg(unix)]
    pinned_root_id: (u64, u64),
    #[cfg(unix)]
    pinned_lock_id: (u64, u64),
    cas: CasStore,
    index_digest: Option<Digest>,
    records: BTreeMap<(String, u32), OracleCaptureRecord>,
    active_version: BTreeMap<String, u32>,
    fixture_budget_bytes: u64,
    fixture_used_bytes: u64,
}

/// Closing the lock file may not unlock it: a subprocess that another thread is starting keeps a
/// copy of the handle, and the lock with it, until it runs its program.
impl Drop for OracleStore {
    fn drop(&mut self) {
        let _ = self.store_lock.unlock();
    }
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
            store_lock: lock_file,
            #[cfg(unix)]
            pinned_root_id,
            #[cfg(unix)]
            pinned_lock_id,
            cas,
            index_digest: None,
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
        let records = decode_index(&raw, self.fixture_budget_bytes)?;
        self.index_digest = Some(hash(&raw));
        self.records.clear();
        self.active_version.clear();
        self.fixture_used_bytes = 0;
        for rec in records {
            self.fixture_used_bytes += rec.payload_bytes;
            if rec.tombstoned_by_version.is_none() {
                self.active_version.insert(rec.oracle_id.clone(), rec.version);
            }
            self.records.insert((rec.oracle_id.clone(), rec.version), rec);
        }
        Ok(())
    }

    fn verify_index(&self) -> Result<(), OracleError> {
        self.verify_pinned_root()?;
        let current = read_regular_bounded_opt(&self.index_path(), MAX_ORACLE_INDEX_BYTES + 4096)?;
        if current.as_deref().map(hash) != self.index_digest {
            return Err(OracleError::Cas("oracle index changed since open".into()));
        }
        Ok(())
    }

    fn persist_records(&self, records: &[&OracleCaptureRecord]) -> Result<Digest, OracleError> {
        let body = encode_oracle_records(records)?;
        let framed = frame::encode(
            FMT_ORACLE_INDEX_KIND,
            ORACLE_INDEX_VERSION.current(),
            &body,
            MAX_ORACLE_INDEX_BYTES,
        )
        .map_err(|e| OracleError::Cas(format!("encode oracle index: {e}")))?;
        self.verify_index()?;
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
        if let Err(e) = self.verify_index() {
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
        Ok(hash(&framed))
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
        self.verify_index()?;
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
        self.index_digest = Some(self.persist_records(&refs)?);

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
        self.verify_index()?;
        let capture = self.read_record(oracle_id, version)?;
        self.verify_index()?;
        Ok(capture)
    }

    fn read_record(&self, oracle_id: &str, version: u32) -> Result<VerifiedOracle, OracleError> {
        let Some(record) = self.records.get(&(oracle_id.to_owned(), version)) else {
            return Err(OracleError::OracleNotFound {
                oracle_id: oracle_id.to_owned(),
                version,
            });
        };
        record.validate()?;

        let tampered = |detail: String| OracleError::TamperedPayload {
            oracle_id: oracle_id.into(), version, detail,
        };
        let open = |digest| self.cas.open_verified(Digest::from_bytes(digest))
            .map_err(|e| tampered(e.to_string()));
        let mut input = open(record.inputs_digest)?;
        let mut output = open(record.outputs_digest)?;
        // A correctly framed index can still understate a CAS payload's size.
        // Compare both verified lengths before allocating either buffer.
        if input.remaining_bytes().checked_add(output.remaining_bytes()) != Some(record.payload_bytes) {
            return Err(tampered("verified payload length disagrees with the capture record".into()));
        }
        let mut inputs = Vec::new();
        let mut outputs = Vec::new();
        input.read_to_end(&mut inputs).map_err(|e| tampered(e.to_string()))?;
        output.read_to_end(&mut outputs).map_err(|e| tampered(e.to_string()))?;
        Ok(VerifiedOracle {
            record: record.clone(),
            inputs,
            outputs,
        })
    }

    /// Verify 100% of active pinned oracles (`GATE-COUP-01` fixture coverage check).
    /// Refuses `OracleError::EmptyStore` when zero active oracles are pinned (no vacuous `Ok(0)`).
    pub fn verify_all_active(&self) -> Result<usize, OracleError> {
        self.verify_index()?;
        if self.active_version.is_empty() {
            return Err(OracleError::EmptyStore);
        }
        let mut verified = 0usize;
        for (id, &ver) in &self.active_version {
            self.read_record(id, ver)?;
            verified += 1;
        }
        self.verify_index()?;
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

/// Open a regular file without following a link, refusing one longer than `max_bytes`. Errors call it `what`.
pub(crate) fn open_regular_bounded_opt(path: &Path, max_bytes: u64, what: &str) -> Result<Option<fs::File>, OracleError> {
    let sm = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(OracleError::Cas(format!("stat {what}: {e}"))),
        Ok(m) => m,
    };
    if sm.file_type().is_symlink() || !sm.file_type().is_file() {
        return Err(OracleError::Cas(format!(
            "refusing symlink or non-regular {what} `{}`",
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
        .map_err(|e| OracleError::Cas(format!("open {what}: {e}")))?;
    let fm = file
        .metadata()
        .map_err(|e| OracleError::Cas(format!("fstat {what}: {e}")))?;
    if !fm.file_type().is_file() {
        return Err(OracleError::Cas(format!(
            "refusing non-regular {what} `{}`",
            path.display()
        )));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if (sm.dev(), sm.ino()) != (fm.dev(), fm.ino()) {
            return Err(OracleError::Cas(format!(
                "{what} identity changed during open `{}`",
                path.display()
            )));
        }
    }
    if fm.len() > max_bytes {
        return Err(OracleError::Cas(format!("{what} exceeds {max_bytes}-byte limit")));
    }
    Ok(Some(file))
}

pub(crate) fn read_regular_bounded_opt(path: &Path, max_bytes: usize) -> Result<Option<Vec<u8>>, OracleError> {
    let Some(file) = open_regular_bounded_opt(path, max_bytes as u64, "oracle index")? else {
        return Ok(None);
    };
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

#[cfg(test)]
mod index_tests {
    use super::*;

    fn frame_rows(rows: &[&OracleCaptureRecord]) -> Vec<u8> {
        frame::encode(
            FMT_ORACLE_INDEX_KIND, ORACLE_INDEX_VERSION.current(),
            &encode_oracle_records(rows).unwrap(), MAX_ORACLE_INDEX_BYTES,
        ).unwrap()
    }

    #[test]
    fn valid_frame_cannot_hide_rewritten_history_or_unpinned_roots() {
        let mut first = OracleCaptureRecord {
            oracle_id: "OR-A".into(), version: 1, source: "manufactured".into(),
            retrieved_at: "2026-12-01T00:00:00Z".into(), publisher_version: "1".into(),
            licence: "test".into(), command: "independent-sum".into(),
            captured_by: "author".into(), reviewer: "reviewer".into(),
            inputs_digest: [1; 32], outputs_digest: [2; 32], cohort_ids: vec![],
            cfr_edition: None, regulation_derived: false, payload_bytes: 4,
            bead_ref: None, erratum_reason: None, tombstoned_by_version: Some(2),
        };
        let second = OracleCaptureRecord {
            version: 2, bead_ref: Some("BD-041".into()), erratum_reason: Some("new input".into()),
            tombstoned_by_version: None, ..first.clone()
        };
        let decode = |rows: &[&OracleCaptureRecord]| decode_index(&frame_rows(rows), 8);
        assert_eq!(decode(&[&first, &second]).unwrap(), vec![first.clone(), second.clone()]);
        assert!(decode(&[&first]).is_err());
        assert!(decode(&[&second, &first]).is_err());
        assert!(decode(&[&second, &second]).is_err());
        first.tombstoned_by_version = Some(3);
        assert!(decode(&[&first, &second]).is_err());
        first.tombstoned_by_version = None;
        assert!(decode(&[&first, &second]).is_err());
        first.outputs_digest = [0; 32];
        assert!(decode(&[&first]).is_err());
        first.outputs_digest = [2; 32];
        first.reviewer.clear();
        assert!(decode(&[&first]).is_err());
    }

    #[test]
    fn correctly_framed_underreported_cas_bytes_fail_both_readers() {
        let started_at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("fpl-oracle-index-{}-{started_at}", std::process::id()));
        fs::create_dir(&root).expect("fresh test directory");
        let mut store = OracleStore::open(&root, 4).unwrap();
        let mut record = store.pin_oracle(OracleCaptureRecord {
            oracle_id: "OR-A".into(), version: 1, source: "manufactured".into(),
            retrieved_at: "2026-12-01T00:00:00Z".into(), publisher_version: "1".into(),
            licence: "test".into(), command: "independent-sum".into(),
            captured_by: "author".into(), reviewer: "reviewer".into(),
            inputs_digest: [0; 32], outputs_digest: [0; 32], cohort_ids: vec![],
            cfr_edition: None, regulation_derived: false, payload_bytes: 0,
            bead_ref: None, erratum_reason: None, tombstoned_by_version: None,
        }, b"123", b"6").unwrap();
        drop(store);
        record.payload_bytes = 1;
        fs::write(root.join("oracles.fpln"), frame_rows(&[&record])).unwrap();
        assert!(matches!(fpline_object::capture::inspect_capture(&root, "OR-A", None, None),
            Err(OracleError::TamperedPayload { .. })));
        let reopened = OracleStore::open(&root, 1).unwrap();
        assert!(matches!(reopened.verify_all_active(), Err(OracleError::TamperedPayload { .. })));
    }
}
