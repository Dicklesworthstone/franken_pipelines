//! CAS-pinned `FMT-ORACLE-1` oracle store (BD-041, §51.3, INV-COUP-02, INV-COUP-07).
//!
//! Oracles are content-addressed in `fpline-object` CAS (`FMT-CAS-1`), carry mandatory
//! independent provenance (`reviewer != captured_by`), reject candidate-generated expected
//! values, require `cfr_edition` for regulation-derived oracles, and tombstone superseded
//! versions without deleting or overwriting historical evidence.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use fpline_core::Digest;
use fpline_core::hash::Hasher;
use fpline_object::{CasError, CasStore};

/// Default M0 fixture-bytes budget (64 MiB).
pub const DEFAULT_FIXTURE_BUDGET_BYTES: u64 = 64 * 1024 * 1024;

/// Candidate binary/crate tokens prohibited in oracle generation commands (anti-circularity).
const FORBIDDEN_CANDIDATE_TOKENS: &[&str] = &[
    "fpline ",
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
        if self.captured_by.trim() == self.reviewer.trim() {
            return Err(OracleError::SelfReviewed {
                oracle_id: self.oracle_id.clone(),
                actor: self.captured_by.clone(),
            });
        }
        let lower_cmd = self.command.to_ascii_lowercase();
        for tok in FORBIDDEN_CANDIDATE_TOKENS {
            if lower_cmd.contains(tok) {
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
    cas: CasStore,
    records: BTreeMap<(String, u32), OracleCaptureRecord>,
    active_version: BTreeMap<String, u32>,
    fixture_budget_bytes: u64,
    fixture_used_bytes: u64,
}

impl OracleStore {
    pub fn open(cas_root: &Path, fixture_budget_bytes: u64) -> Result<Self, OracleError> {
        let cas = CasStore::open(cas_root)?;
        Ok(Self {
            cas,
            records: BTreeMap::new(),
            active_version: BTreeMap::new(),
            fixture_budget_bytes,
            fixture_used_bytes: 0,
        })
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

        let (in_manifest, _) = self.cas.put_bytes(inputs)?;
        let (out_manifest, _) = self.cas.put_bytes(outputs)?;
        record.inputs_digest = *in_manifest.root.as_bytes();
        record.outputs_digest = *out_manifest.root.as_bytes();
        record.payload_bytes = added_bytes;
        record.tombstoned_by_version = None;

        // Tombstone prior active version while keeping its bytes and record immutable.
        if let Some(&prev_ver) = self.active_version.get(&record.oracle_id)
            && let Some(prev) = self.records.get_mut(&(record.oracle_id.clone(), prev_ver))
        {
            prev.tombstoned_by_version = Some(record.version);
        }

        self.fixture_used_bytes += added_bytes;
        self.active_version
            .insert(record.oracle_id.clone(), record.version);
        self.records.insert(key, record.clone());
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
    pub fn verify_all_active(&self) -> Result<usize, OracleError> {
        let mut verified = 0usize;
        for (id, &ver) in &self.active_version {
            let _ = self.verify_and_read(id, ver)?;
            verified += 1;
        }
        Ok(verified)
    }
}
